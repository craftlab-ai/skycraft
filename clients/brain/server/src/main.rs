mod server;

use std::net::SocketAddr;

fn main() {
    if let Err(error) = run() {
        eprintln!("freefall-brain: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut bind: SocketAddr = "127.0.0.1:8765".parse().expect("valid default address");
    let mut provider = std::env::var("FREEFALL_PROVIDER").unwrap_or_else(|_| "ollama:qwen2.5vl:7b".into());
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--bind" => {
                bind = args
                    .next()
                    .ok_or("--bind needs an address, for example 127.0.0.1:8765")?
                    .parse()
                    .map_err(|_| "invalid --bind address")?;
            }
            "--provider" => {
                provider = args.next().ok_or("--provider needs vendor:model")?;
            }
            "--help" | "-h" => {
                println!(
                    "Freefall Rust brain (Windows client)\n\nUsage: freefall-brain [--bind 127.0.0.1:8765] [--provider vendor:model]\n\nProvider keys are read from their standard environment variables. Defaults to ollama:qwen2.5vl:7b."
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}; use --help")),
        }
    }
    server::serve(bind, provider)
}
