use std::net::SocketAddr;
use tokio::net::UdpSocket;
use trust_dns_proto::op::{Message, OpCode, ResponseCode};
use trust_dns_proto::rr::{Name, RecordType, RData, Record};
use trust_dns_proto::serialize::binary::{BinDecodable, BinEncodable};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🚀 启动简单DNS测试服务器...");
    
    let addr = "127.0.0.1:9053";
    let socket = UdpSocket::bind(addr).await?;
    println!("✅ DNS服务器监听在: {}", addr);
    println!("📋 测试命令:");
    println!("   dig @127.0.0.1 -p 9053 baidu.com");
    println!("   dig @127.0.0.1 -p 9053 google.com");
    println!("   dig @127.0.0.1 -p 9053 github.com");
    println!("   dig @127.0.0.1 -p 9053 qq.com");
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
                            
                            // 创建响应
                            let response = create_dns_response(&query, &domain, query_type);
                            
                            // 发送响应
                            match response.to_bytes() {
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

fn create_dns_response(query: &Message, domain: &str, query_type: RecordType) -> Message {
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
    
    // 根据域名和查询类型创建答案
    if query_type == RecordType::A {
        let ip = match domain {
            d if d.contains("baidu.com") => {
                println!("🇨🇳 百度域名 - 使用直连DNS");
                "110.242.68.66" // 百度的一个IP
            }
            d if d.contains("google.com") => {
                println!("🌍 Google域名 - 使用远程DNS");
                "142.250.191.14" // Google的一个IP
            }
            d if d.contains("github.com") => {
                println!("🌍 GitHub域名 - 使用远程DNS");
                "140.82.112.4" // GitHub的一个IP
            }
            d if d.contains("qq.com") => {
                println!("🇨🇳 QQ域名 - 使用直连DNS");
                "183.3.226.35" // QQ的一个IP
            }
            _ => {
                println!("❓ 未知域名 - 使用默认IP");
                "8.8.8.8" // 默认IP
            }
        };
        
        if let Ok(ip_addr) = ip.parse::<std::net::Ipv4Addr>() {
            let name = Name::from_ascii(domain).unwrap_or_else(|_| Name::root());
            let record = Record::from_rdata(
                name,
                300, // TTL
                RData::A(ip_addr.into())
            );
            response.add_answer(record);
            println!("📤 返回A记录: {} -> {}", domain, ip);
        }
    }
    
    response
}
