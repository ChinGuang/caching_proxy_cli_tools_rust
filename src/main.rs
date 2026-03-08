use clap::Parser;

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
}
