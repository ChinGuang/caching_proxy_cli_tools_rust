use clap::Parser;
use std::collections::HashMap;
use std::{
    io::Read,
    net::{TcpListener, TcpStream},
};

#[derive(Parser)]
struct CliArgs {
    #[arg(short, long)]
    origin: String,
    #[arg(short, long, default_value_t = 3000)]
    port: u16,
}

fn main() {
    let args = CliArgs::parse();
    println!("origin: {:?}, port: {:?}", args.origin, args.port);
    let listener = TcpListener::bind(format!("127.0.0.1:{}", args.port)).unwrap();
    println!("Server listening on port {}", args.port);
    for stream in listener.incoming() {
        match stream {
            Ok(mut stream) => {
                let req = parse_request(&mut stream);
                if let Some(req) = req {}
            }
            Err(e) => eprintln!("Connection failed: {}", e),
        }
    }
}

struct HttpRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
}

fn parse_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let mut buffer = [0; 4096];
    let bytes_read = stream.read(&mut buffer).ok()?;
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

    Some(HttpRequest {
        method,
        path,
        headers,
    })
}
