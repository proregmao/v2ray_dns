use std::net::{SocketAddr, IpAddr};
use tokio::net::UdpSocket;
use trust_dns_proto::op::{Message, OpCode, ResponseCode};
use trust_dns_proto::rr::{RecordType, RData, Record};
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};
use rand::Rng;
use smart_dns_server::system::port_manager::PortManager;
use smart_dns_server::classifier::{DomainClassifier, DomainCategory, GeoSiteDatabase};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🚀 启动真实DNS分流服务器...");

    // 初始化域名分类器
    println!("📚 初始化域名分类器...");
    let mut classifier = DomainClassifier::new()?;

    // 加载默认规则
    classifier.load_default_rules()?;
    println!("✅ 域名分类器初始化完成，加载了 {} 条规则", classifier.get_rules_count());

    // 使用端口管理器自动选择可用端口
    let mut port_manager = PortManager::new();
    let selected_port = port_manager.find_available_port().await?;

    let addr = format!("127.0.0.1:{}", selected_port);
    let socket = UdpSocket::bind(&addr).await?;
    println!("✅ DNS服务器监听在: {}", addr);
    println!("📋 测试命令:");
    println!("   dig @127.0.0.1 -p {} baidu.com", selected_port);
    println!("   dig @127.0.0.1 -p {} google.com", selected_port);
    println!("   dig @127.0.0.1 -p {} github.com", selected_port);
    println!("   dig @127.0.0.1 -p {} qq.com", selected_port);
    println!("   dig @127.0.0.1 -p {} chatgpt.com", selected_port);
    println!();
    
    let mut buf = [0; 512];
    
    loop {
        match socket.recv_from(&mut buf).await {
            Ok((len, src)) => {
                println!("📨 收到来自 {} 的DNS查询 ({} bytes)", src, len);
                
                // 解析DNS查询
                match Message::from_bytes(&buf[..len]) {
                    Ok(query) => {
                        println!("🔍 查询详情:");
                        for query_item in query.queries() {
                            let domain = query_item.name().to_string();
                            let query_type = query_item.query_type();
                            println!("   域名: {}", domain);
                            println!("   类型: {:?}", query_type);
                            
                            // 智能分流决策（使用GeoSite数据库）
                            let upstream_dns = classify_domain_with_geosite(&domain, &mut classifier);
                            println!("   分流决策: {}", upstream_dns.description);
                            
                            // 查询上游DNS
                            match query_upstream_dns(&domain, query_type, &upstream_dns.server).await {
                                Ok(response) => {
                                    // 创建响应
                                    let dns_response = create_dns_response(&query, response);
                                    
                                    // 发送响应
                                    match dns_response.to_bytes() {
                                        Ok(response_bytes) => {
                                            if let Err(e) = socket.send_to(&response_bytes, src).await {
                                                println!("❌ 发送响应失败: {}", e);
                                            } else {
                                                println!("✅ 响应已发送");
                                            }
                                        }
                                        Err(e) => {
                                            println!("❌ 序列化响应失败: {}", e);
                                        }
                                    }
                                }
                                Err(e) => {
                                    println!("❌ 上游DNS查询失败: {}", e);
                                    // 发送错误响应
                                    let error_response = create_error_response(&query, ResponseCode::ServFail);
                                    if let Ok(response_bytes) = error_response.to_bytes() {
                                        let _ = socket.send_to(&response_bytes, src).await;
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        println!("❌ 解析DNS查询失败: {}", e);
                    }
                }
                println!("---");
            }
            Err(e) => {
                println!("❌ 接收数据失败: {}", e);
            }
        }
    }
}

struct UpstreamDns {
    server: String,
    description: String,
}

fn classify_domain_with_geosite(domain: &str, classifier: &mut DomainClassifier) -> UpstreamDns {
    match classifier.classify(domain) {
        Ok(result) => {
            match result.category {
                DomainCategory::Direct => {
                    UpstreamDns {
                        server: "223.5.5.5:53".to_string(),  // 阿里DNS
                        description: format!("🇨🇳 中国域名 - 使用国内DNS (223.5.5.5) [{}]", result.matched_rule),
                    }
                }
                DomainCategory::Proxy => {
                    UpstreamDns {
                        server: "1.1.1.1:53".to_string(),  // Cloudflare DNS
                        description: format!("🌍 国外域名 - 使用国外DNS (1.1.1.1) [{}]", result.matched_rule),
                    }
                }
                DomainCategory::Block => {
                    UpstreamDns {
                        server: "1.1.1.1:53".to_string(),  // 阻断域名也用国外DNS
                        description: format!("🚫 阻断域名 - 使用国外DNS (1.1.1.1) [{}]", result.matched_rule),
                    }
                }
                DomainCategory::Default => {
                    // 默认情况下，未知域名视为国外域名
                    UpstreamDns {
                        server: "1.1.1.1:53".to_string(),  // Cloudflare DNS
                        description: format!("🌍 默认域名 - 使用国外DNS (1.1.1.1) [{}]", result.matched_rule),
                    }
                }
            }
        }
        Err(e) => {
            println!("⚠️ 域名分类失败: {} - {}", domain, e);
            // 分类失败时，默认使用国外DNS
            UpstreamDns {
                server: "1.1.1.1:53".to_string(),
                description: "⚠️ 分类失败 - 使用国外DNS (1.1.1.1)".to_string(),
            }
        }
    }
}

async fn query_upstream_dns(domain: &str, query_type: RecordType, upstream: &str) -> Result<Vec<IpAddr>, Box<dyn std::error::Error>> {
    use std::str::FromStr;
    use trust_dns_proto::rr::Name;
    use trust_dns_proto::op::Query;

    let upstream_addr: SocketAddr = upstream.parse()?;

    // 创建UDP套接字连接到上游DNS
    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.connect(upstream_addr).await?;

    // 构造DNS查询
    let name = Name::from_str(domain)?;
    let query = Query::query(name, query_type);

    let mut message = Message::new();
    message.set_id(rand::thread_rng().gen::<u16>());
    message.set_message_type(trust_dns_proto::op::MessageType::Query);
    message.set_op_code(OpCode::Query);
    message.set_recursion_desired(true);
    message.add_query(query);

    // 序列化查询
    let query_bytes = message.to_bytes()?;

    // 发送查询
    socket.send(&query_bytes).await?;

    // 接收响应
    let mut buf = [0; 512];
    let len = socket.recv(&mut buf).await?;

    // 解析响应
    let response = Message::from_bytes(&buf[..len])?;

    let mut ips = Vec::new();

    // 提取IP地址
    for record in response.answers() {
        match record.data() {
            Some(RData::A(ipv4)) => {
                ips.push(IpAddr::V4(ipv4.0));
                println!("📤 从上游DNS获取A记录: {} -> {}", domain, ipv4.0);
            }
            Some(RData::AAAA(ipv6)) => {
                ips.push(IpAddr::V6(ipv6.0));
                println!("📤 从上游DNS获取AAAA记录: {} -> {}", domain, ipv6.0);
            }
            _ => {}
        }
    }

    if ips.is_empty() {
        return Err("未获取到有效IP地址".into());
    }

    Ok(ips)
}

fn create_dns_response(query: &Message, ips: Vec<IpAddr>) -> Message {
    let mut response = Message::new();
    
    // 设置响应头
    response.set_id(query.id());
    response.set_message_type(trust_dns_proto::op::MessageType::Response);
    response.set_op_code(OpCode::Query);
    response.set_authoritative(false);
    response.set_recursion_desired(query.recursion_desired());
    response.set_recursion_available(true);
    response.set_response_code(ResponseCode::NoError);
    
    // 复制查询部分
    for q in query.queries() {
        response.add_query(q.clone());
    }
    
    // 添加答案记录
    for q in query.queries() {
        let name = q.name().clone();
        for ip in &ips {
            let record = match ip {
                IpAddr::V4(ipv4) => {
                    Record::from_rdata(name.clone(), 300, RData::A((*ipv4).into()))
                }
                IpAddr::V6(ipv6) => {
                    Record::from_rdata(name.clone(), 300, RData::AAAA((*ipv6).into()))
                }
            };
            response.add_answer(record);
        }
    }
    
    response
}

fn create_error_response(query: &Message, error_code: ResponseCode) -> Message {
    let mut response = Message::new();
    
    // 设置响应头
    response.set_id(query.id());
    response.set_message_type(trust_dns_proto::op::MessageType::Response);
    response.set_op_code(OpCode::Query);
    response.set_authoritative(false);
    response.set_recursion_desired(query.recursion_desired());
    response.set_recursion_available(true);
    response.set_response_code(error_code);
    
    // 复制查询部分
    for q in query.queries() {
        response.add_query(q.clone());
    }
    
    response
}
