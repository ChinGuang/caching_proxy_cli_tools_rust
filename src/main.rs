use clap::{ArgGroup, Parser};
use http_body_util::{BodyExt, Full};
use hyper::{Method, Request, body::Bytes};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use std::collections::HashMap;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
};
mod redis;
use redis::RedisModule;

#[derive(Parser)]
#[command(group(
    ArgGroup::new("action")
        .required(true) // Ensures at least one is provided
        .args(["origin", "clear_cache"]),
))]
struct CliArgs {
    #[arg(short, long)]
    origin: Option<String>,
    #[arg(short, long, default_value_t = 3000)]
    port: u16,
    #[arg(short, long, default_value_t = false)]
    clear_cache: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args = CliArgs::parse();
    println!("origin: {:?}, port: {:?}", args.origin, args.port);
    let mut redis_module = RedisModule::new("redis://127.0.0.1/").await?;
    if args.clear_cache {
        redis_module.clear().await?;
        println!("Cleared Cache");
        return Ok(());
    }
    let listener = TcpListener::bind(format!("127.0.0.1:{}", args.port)).await?;
    println!("Server listening on port {}", args.port);
    loop {
        let (mut socket, _) = listener.accept().await?;
        match process_socket(&mut socket, &args, &mut redis_module).await {
            Ok(_) => {}
            Err(e) => eprintln!("Error: {}", e),
        }
    }
}

struct HttpRequest {
    method: Method,
    path: String,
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
        method: method.parse::<Method>().expect("Invalid HTTP method"),
        path,
        body,
    })
}

async fn process_socket(
    socket: &mut TcpStream,
    args: &CliArgs,
    redis_module: &mut RedisModule,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let req = parse_request(socket).await;
    if let Some(req) = req {
        let method_str = req.method.to_string();
        let cache_key = format!("{}{}", method_str, req.path);
        let cache_body = redis_module.hget(&method_str, &cache_key).await?;
        if let Some(cache_body) = cache_body {
            let cache_body = format!("{}{}", cache_body, std::str::from_utf8(&req.body)?);
            println!("Cached response: {}", cache_body);
            let response_line = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Cache: HIT\r\n\r\n{}",
                cache_body.len(),
                cache_body
            );

            socket.write_all(response_line.as_bytes()).await?;
            return Ok(());
        }
        if args.origin.is_none() {
            return Ok(());
        }
        send_proxy_request(socket, &req, &args.origin.clone().unwrap(), redis_module).await?;
    }
    Ok(())
}

async fn send_proxy_request(
    socket: &mut TcpStream,
    req: &HttpRequest,
    origin: &str,
    redis_module: &mut RedisModule,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut url = format!("{}{}", origin, req.path).parse::<hyper::Uri>()?;
    let https = hyper_rustls::HttpsConnectorBuilder::new()
        .with_native_roots()
        .expect("no native root CA certificates found")
        .https_only()
        .enable_http1()
        .build();
    let client = Client::builder(TokioExecutor::new()).build(https);
    let mut redirects = 0;
    const MAX_REDIRECTS: usize = 5;
    loop {
        let proxy_req = Request::builder()
            .uri(url.clone())
            .method(&req.method)
            .header(hyper::header::HOST, url.host().unwrap())
            .body(Full::new(Bytes::from(req.body.clone())))?;

        let mut proxy_resp = client.request(proxy_req).await?;
        if proxy_resp.status().is_redirection() && redirects < MAX_REDIRECTS {
            redirects += 1;
            if let Some(location) = proxy_resp.headers().get(hyper::header::LOCATION) {
                let loc_str = location.to_str()?;
                url = if loc_str.starts_with("http") {
                    loc_str.parse()?
                } else {
                    format!("{}{}", origin, loc_str).parse()?
                };
                continue;
            }
        }

        println!("Response: {:?}", proxy_resp.status());
        let status_line = format!(
            "{:?} {} {}\r\n",
            proxy_resp.version(),
            proxy_resp.status().as_u16(),
            proxy_resp.status().canonical_reason().unwrap_or("")
        );
        socket.write_all(status_line.as_bytes()).await?;
        for (name, value) in proxy_resp.headers() {
            let header_line = format!("{}: {}\r\n", name, value.to_str().unwrap_or(""));
            socket.write_all(header_line.as_bytes()).await?;
        }
        socket
            .write_all(format!("X-Cache: MISS\r\n").as_bytes())
            .await?;
        socket.write_all(b"\r\n").await?;
        println!("Response headers: {:?}", proxy_resp.headers());
        while let Some(frame) = proxy_resp.frame().await {
            let frame = frame?;
            if let Some(chunk) = frame.data_ref() {
                let chunk_str = String::from_utf8_lossy(chunk);
                println!("Body Chunk: {}", chunk_str);
                let cache_key = format!("{}{}", req.method.to_string(), req.path);
                socket.write_all(chunk).await?;
                redis_module
                    .hset(&req.method.to_string(), &cache_key, &chunk_str)
                    .await?;
            }
        }

        break;
    }
    Ok(())
}
