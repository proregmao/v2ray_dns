use trust_dns_proto::op::Message;
use trust_dns_proto::serialize::binary::BinDecodable;

#[tokio::main]
async fn main() {
    // 创建一个简单的DNS查询来测试解析
    println!("🧪 创建测试DNS查询...");

    use trust_dns_proto::op::{Query, OpCode};
    use trust_dns_proto::rr::{Name, RecordType};
    use trust_dns_proto::serialize::binary::BinEncodable;

    // 创建一个简单的DNS查询
    let name = Name::from_ascii("baidu.com").unwrap();
    let query = Query::query(name, RecordType::A);
    let mut message = Message::new();
    message.set_id(12345);
    message.set_op_code(OpCode::Query);
    message.set_recursion_desired(true);
    message.add_query(query);

    // 序列化为字节
    let buffer = message.to_bytes().unwrap();

    println!("生成的DNS查询数据长度: {} 字节", buffer.len());

    println!("🧪 测试DNS数据解析...");
    println!("数据长度: {} 字节", buffer.len());
    
    // 尝试解析我们自己生成的DNS消息
    match Message::from_bytes(&buffer) {
        Ok(message) => {
            println!("✅ DNS消息解析成功！");
            println!("消息ID: {}", message.id());
            println!("查询数量: {}", message.queries().len());
            
            for query in message.queries() {
                println!("域名: {}", query.name());
                println!("查询类型: {:?}", query.query_type());
            }
        }
        Err(e) => {
            println!("❌ DNS消息解析失败: {}", e);
            
            // 尝试使用不同的方法
            println!("尝试使用BinDecodable::from_bytes...");
            match Message::from_bytes(&buffer) {
                Ok(message) => {
                    println!("✅ 使用BinDecodable解析成功！");
                }
                Err(e2) => {
                    println!("❌ BinDecodable也失败: {}", e2);
                }
            }
        }
    }
}
