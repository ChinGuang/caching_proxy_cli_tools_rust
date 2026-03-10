use clap::Parser;
use http_body_util::Full;
use hyper::{Request, body::Bytes};
use hyper_util::rt::TokioIo;
use std::collections::HashMap;
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
};

#[derive(Parser)]
struct CliArgs {
    #[arg(short, long)]
    origin: String,
    #[arg(short, long, default_value_t = 3000)]
    port: u16,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args = CliArgs::parse();
    println!("origin: {:?}, port: {:?}", args.origin, args.port);
    let listener = TcpListener::bind(format!("127.0.0.1:{}", args.port)).await?;
    println!("Server listening on port {}", args.port);
    loop {
        let (mut socket, _) = listener.accept().await?;
        process_socket(&mut socket, &args).await;
    }
}

struct HttpRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

async fn parse_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let mut buffer = [0; 4096];
    let bytes_read = stream.read(&mut buffer).await.ok()?;
    let request_str = String::from_utf8_lossy(&buffer[..bytes_read]);

    let mut lines = request_str.lines();
    let request_line = lines.next()?;
    let mut parts = request_line.split_whitespace();

    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = HashMap::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(": ") {
            headers.insert(key.to_lowercase(), value.to_string());
        }
    }

    let content_length = headers
        .get("content-length")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = vec![0; content_length];
    if content_length > 0 {
        stream.read_exact(&mut body).await.ok()?;
    }

    Some(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

async fn process_socket(
    socket: &mut TcpStream,
    args: &CliArgs,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let req = parse_request(socket).await;
    if let Some(req) = req {
        let url = format!("{}{}", args.origin, req.path).parse::<hyper::Uri>()?;

        let host = url.host().expect("uri has no host");
        let port = url.port_u16().unwrap_or(80);

        let address = format!("{}:{}", host, port);
        let stream = TcpStream::connect(address).await.unwrap();

        let io = TokioIo::new(stream);

        let (mut sender, conn) =
            hyper::client::conn::http1::handshake::<_, Full<Bytes>>(io).await?;
        tokio::task::spawn(async move {
            if let Err(err) = conn.await {
                println!("Connection failed: {:?}", err);
            }
        });
        let authority = url.authority().unwrap().clone();

        let body = Full::new(Bytes::from(req.body));

        let proxy_req = Request::builder()
            .uri(url)
            .header(hyper::header::HOST, authority.as_str())
            .body(body)?;
        let proxy_resp = sender.send_request(proxy_req).await?;

        println!("Response status: {}", proxy_resp.status());
    }
    Ok(())
}
