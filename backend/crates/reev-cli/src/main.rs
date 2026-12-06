use reev_cli::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cli = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}\n\n{}", e.0, help_full());
            std::process::exit(2);
        }
    };
    match cli.command {
        Command::Version => println!("{VERSION}"),
        Command::Help => println!("{}", help_full()),
        Command::SkillsList { all, json } => {
            let env = |k: &str| std::env::var(k).ok();
            let dir = match resolve_data_dir(&cli, &env) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("reev: {}", e.0);
                    std::process::exit(2);
                }
            };
            let ws = match resolve_cwd(&cli, &|| std::env::current_dir().ok()) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("reev: {}", e.0);
                    std::process::exit(2);
                }
            };
            if let Err(m) = check_cwd(&ws) {
                eprintln!("{m}");
                std::process::exit(1);
            }
            let doc = reev_android::skills_glue::skills_list(&dir, Some(ws.as_path()), all);
            if json {
                match serde_json::to_string_pretty(&doc) {
                    Ok(s) => println!("{s}"),
                    Err(e) => {
                        eprintln!("reev: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                print!("{}", render_skills_list(&doc));
            }
        }
        Command::Doctor { json, verbose, deep: false } => {
            let env = |k: &str| std::env::var(k).ok();
            let cwd = match resolve_cwd(&cli, &|| std::env::current_dir().ok()) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("reev: {}", e.0);
                    std::process::exit(2);
                }
            };
            if let Err(m) = check_cwd(&cwd) {
                eprintln!("{m}");
                std::process::exit(1);
            }
            let dir = resolve_data_dir(&cli, &env).ok();
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            let doc = doctor_report(&cwd, &exe, dir.as_deref());
            if json {
                match serde_json::to_string_pretty(&doc) {
                    Ok(s) => println!("{s}"),
                    Err(e) => {
                        eprintln!("reev: {e}");
                        std::process::exit(1);
                    }
                }
            } else {
                print!("{}", render_doctor(&doc, verbose));
            }
        }
        Command::Doctor { .. } | Command::Serve | Command::AppServerStdio => {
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
                Command::Doctor { .. } => println!("{}", rt.selftest()),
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
