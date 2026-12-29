use zmail_core::Store;
use zmail_mcp::{DEFAULT_PORT, HttpServer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let port = match args.as_slice() {
        [] => DEFAULT_PORT,
        [flag] if flag == "--http" => DEFAULT_PORT,
        [flag, port] if flag == "--http" => port.parse::<u16>().map_err(|_| "端口无效")?,
        _ => return Err("用法：zmail-mcp [--http [端口号]]".into()),
    };
    let path = Store::location()?;
    if !path.is_file() {
        return Err("请先启动 ZMail 并创建连接".into());
    }
    let server = HttpServer::bind(port)?;
    println!("{}", server.url());
    server.serve(path).await?;
    Ok(())
}
