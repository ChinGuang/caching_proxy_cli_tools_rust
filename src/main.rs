use clap::Parser;
use std::net::TcpListener;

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
            Ok(stream) => {}
            Err(e) => eprintln!("Connection failed: {}", e),
        }
    }
}
