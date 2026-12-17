mod server;

use std::net::SocketAddr;
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("freefall-brain: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    load_user_environment();
    let mut bind: SocketAddr = "127.0.0.1:8765".parse().expect("valid default address");
    let mut provider = std::env::var("FREEFALL_PROVIDER").unwrap_or_else(|_| {
        if std::env::var_os("MISTRAL_API_KEY").is_some() {
            "mistral:ministral-8b-2512".into()
        } else {
            "ollama:qwen2.5vl:7b".into()
        }
    });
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
                    "Freefall Rust brain (Windows client)\n\nUsage: freefall-brain [--bind 127.0.0.1:8765] [--provider vendor:model]\n\nProvider keys are read from environment variables or the user's ~/.env file. With MISTRAL_API_KEY set, the default is mistral:ministral-8b-2512; otherwise it is ollama:qwen2.5vl:7b."
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument {other}; use --help")),
        }
    }
    server::serve(bind, provider)
}

/// Load only the brain's supported user-level settings, without printing them.
/// This lets a Windows desktop launch use credentials stored outside the repo.
fn load_user_environment() {
    let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) else {
        return;
    };
    let path = PathBuf::from(home).join(".env");
    let Ok(contents) = std::fs::read_to_string(path) else {
        return;
    };
    for line in contents.lines() {
        let Some((name, value)) = parse_user_setting(line) else {
            continue;
        };
        if std::env::var_os(name).is_some() {
            continue;
        }
        // This runs at startup before the server creates worker threads.
        unsafe { std::env::set_var(name, value) };
    }
}

fn parse_user_setting(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let (name, value) = line.split_once('=')?;
    let name = name.trim();
    if !matches!(name, "MISTRAL_API_KEY" | "FREEFALL_PROVIDER") {
        return None;
    }
    let value = value.trim();
    let value = value
        .strip_prefix('\"')
        .and_then(|value| value.strip_suffix('\"'))
        .or_else(|| value.strip_prefix('\'').and_then(|value| value.strip_suffix('\'')))
        .unwrap_or(value);
    (!value.is_empty()).then_some((name, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_env_reads_only_supported_values_and_handles_quotes() {
        assert_eq!(
            parse_user_setting(" MISTRAL_API_KEY = 'test-key' "),
            Some(("MISTRAL_API_KEY", "test-key"))
        );
        assert_eq!(
            parse_user_setting("FREEFALL_PROVIDER=mistral:ministral-8b-2512"),
            Some(("FREEFALL_PROVIDER", "mistral:ministral-8b-2512"))
        );
        assert_eq!(parse_user_setting("# MISTRAL_API_KEY=ignored"), None);
        assert_eq!(parse_user_setting("OTHER_SECRET=ignored"), None);
    }
}
