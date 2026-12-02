use reev_cli::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("reev: {}\n{}", e.0, help_text());
            std::process::exit(2);
        }
    };
    match cli.command {
        Command::Version => println!("reev {VERSION}"),
        Command::Help => println!("{}", help_text()),
        Command::Doctor | Command::Serve | Command::AppServerStdio => {
            let env = |k: &str| std::env::var(k).ok();
            let dir = match resolve_data_dir(&cli, &env) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("reev: {}", e.0);
                    std::process::exit(2);
                }
            };
            let cfg = start_config_json(&dir, cli.workspace.as_deref());
            let cfg: reev_android::StartConfig = match serde_json::from_value(cfg) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("reev: bad config: {e}");
                    std::process::exit(1);
                }
            };
            let mut rt = match reev_android::HubRuntime::start(cfg) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("reev: start failed: {e}");
                    std::process::exit(1);
                }
            };
            match cli.command {
                Command::Doctor => println!("{}", rt.selftest()),
                // TODO(integrator): AppServerStdio needs HubRuntime to expose its core AgentClient (inproc.core());
                // until then it serves the hub only. handle_line/run_stdio are ready and tested.
                _ => {
                    eprintln!("reev: hub on 127.0.0.1:{}", rt.info.port);
                    loop {
                        std::thread::park();
                    }
                }
            }
            rt.stop();
        }
    }
}
