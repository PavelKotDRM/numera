use clap::{Parser, Subcommand};
use numera::{
    UiLanguage,
    http::{RunningServer, Settings, address, create_token_file, variable},
    tr,
};
use std::{
    env,
    io::{self, BufRead, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};
mod common;

#[derive(Parser)]
#[command(name = "numera-http", version, about = tr().server_about(), after_help = tr().server_cli_note())]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
    #[arg(long, global = true, help = tr().interface_choice("ru-RU, en-US, zh-CN"))]
    ui_language: Option<UiLanguage>,
    #[arg(short, long, global = true, help = tr().server_config())]
    config: Option<PathBuf>,
    #[arg(long, global = true, value_name = "IP:PORT|off", help = tr().server_bind())]
    bind: Option<String>,
    #[arg(long, global = true, value_name = "IP:PORT|off", help = tr().server_tcp())]
    tcp_bind: Option<String>,
    #[arg(long, global = true, help = tr().server_local())]
    local: Option<PathBuf>,
    #[arg(long, global = true, help = tr().server_cert())]
    tls_cert: Option<PathBuf>,
    #[arg(long, global = true, help = tr().server_key())]
    tls_key: Option<PathBuf>,
    #[arg(long, global = true, help = tr().server_ca())]
    tls_client_ca: Option<PathBuf>,
    #[arg(long, global = true, help = tr().server_token_file())]
    token_file: Option<PathBuf>,
    #[arg(long, global = true, help = tr().server_require())]
    require_token: bool,
    #[arg(long, global = true, value_delimiter = ',', help = tr().server_origins())]
    ws_origins: Vec<String>,
    #[arg(long, global = true, help = tr().server_rate())]
    rate_per_minute: Option<usize>,
    #[arg(long, global = true, help = tr().server_in_flight())]
    max_in_flight: Option<usize>,
    #[arg(long, global = true, help = tr().server_connections())]
    max_connections: Option<usize>,
    #[arg(long, global = true, help = tr().server_idle())]
    idle_seconds: Option<u64>,
    #[arg(long, global = true, help = tr().server_disabled("WebSocket"))]
    no_websocket: bool,
    #[arg(long, global = true, help = tr().server_disabled("JSON-RPC"))]
    no_json_rpc: bool,
    #[arg(long, global = true, help = tr().server_disabled("gRPC"))]
    no_grpc: bool,
    #[arg(long, global = true, help = tr().server_disabled("JSON Lines / JSON-RPC batch"))]
    no_batch: bool,
}

#[derive(Subcommand)]
enum Action {
    #[command(about = tr().server_serve_help())]
    Serve,
    #[command(about = tr().server_console_help())]
    Console,
    #[cfg(feature = "gui")]
    #[command(about = tr().server_gui_help())]
    Gui,
    #[command(about = tr().server_check_help())]
    Check,
    #[command(about = tr().server_show_help())]
    Show,
    #[command(about = tr().server_init_help())]
    Init,
    #[command(about = tr().server_token_help())]
    Token { path: PathBuf },
}

impl Cli {
    fn path(&self) -> PathBuf {
        self.config
            .clone()
            .unwrap_or_else(|| PathBuf::from("numera-server.json"))
    }

    fn settings(&self) -> io::Result<Settings> {
        let mut s = match &self.config {
            Some(path) if !matches!(self.command, Some(Action::Init)) => Settings::load(path)?,
            _ => Settings::default(),
        };
        s.apply_env()?;
        if let Some(value) = &self.bind {
            s.bind = address(value)?;
        }
        if let Some(value) = &self.tcp_bind {
            s.tcp_bind = address(value)?;
        }
        if let Some(value) = &self.local {
            s.local = Some(value.clone());
        }
        if let Some(value) = &self.tls_cert {
            s.tls_cert = Some(value.clone());
        }
        if let Some(value) = &self.tls_key {
            s.tls_key = Some(value.clone());
        }
        if let Some(value) = &self.tls_client_ca {
            s.tls_client_ca = Some(value.clone());
        }
        if let Some(value) = &self.token_file {
            s.token_file = Some(value.clone());
        }
        if !self.ws_origins.is_empty() {
            s.ws_origins.clone_from(&self.ws_origins);
        }
        s.require_token |= self.require_token;
        s.rate_per_minute = self.rate_per_minute.unwrap_or(s.rate_per_minute);
        s.max_in_flight = self.max_in_flight.unwrap_or(s.max_in_flight);
        s.max_connections = self.max_connections.unwrap_or(s.max_connections);
        s.idle_seconds = self.idle_seconds.unwrap_or(s.idle_seconds);
        s.websocket &= !self.no_websocket;
        s.json_rpc &= !self.no_json_rpc;
        s.grpc &= !self.no_grpc;
        s.batch &= !self.no_batch;
        Ok(s)
    }
}

fn display(value: &impl serde::Serialize) -> io::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn announce(server: &RunningServer, settings: &Settings) {
    for endpoint in server.endpoints() {
        eprintln!("Numera {} · {endpoint}", env!("CARGO_PKG_VERSION"));
    }
    if settings.external() && settings.tls_cert.is_none() {
        eprintln!("{}", tr().server_plain_warning());
    }
}

fn set(settings: &mut Settings, args: &str) -> io::Result<()> {
    let bad = || io::Error::other(tr().server_console_bad());
    let (key, value) = args
        .split_once(|c: char| c.is_whitespace() || c == '=')
        .ok_or_else(bad)?;
    let key = key.strip_prefix("--").unwrap_or(key).replace('-', "_");
    let value = value.trim();
    let mut json = serde_json::to_value(&*settings)?;
    let slot = json.get_mut(&key).ok_or_else(bad)?;
    *slot = if key == "ws_origins" {
        if value == "off" {
            serde_json::json!([])
        } else {
            value.split(',').map(str::trim).collect::<Vec<_>>().into()
        }
    } else if slot.is_boolean() {
        match value {
            "on" | "true" => true.into(),
            "off" | "false" => false.into(),
            _ => return Err(bad()),
        }
    } else if slot.is_number() {
        serde_json::from_str(value).map_err(|_| bad())?
    } else if value == "off" {
        serde_json::Value::Null
    } else {
        value.into()
    };
    *settings = serde_json::from_value(json).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(())
}

fn show_changes(active: &Settings, draft: &Settings) -> io::Result<()> {
    let active = serde_json::to_value(active)?;
    let draft = serde_json::to_value(draft)?;
    let mut changes = serde_json::Map::new();
    for (key, value) in active.as_object().expect("settings serialize as an object") {
        if *value != draft[key] {
            changes.insert(
                key.clone(),
                serde_json::json!({"active": value, "draft": draft[key]}),
            );
        }
    }
    display(&changes)
}

fn console(cli: &Cli, mut settings: Settings, token: Option<&str>) -> io::Result<()> {
    let mut path = cli.path();
    let mut owns_path = cli.config.is_some();
    let terminal = io::stdin().is_terminal();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let shutdown = shutdown_signal();
    tokio::pin!(shutdown);
    // Keep signal handling responsive even when the terminal is waiting for a line.
    let (writer, mut input) = tokio::sync::mpsc::channel(4);
    std::thread::Builder::new()
        .name("numera-input".into())
        .spawn(move || {
            for line in io::stdin().lock().lines() {
                if writer.blocking_send(line).is_err() {
                    break;
                }
            }
        })?;
    let mut server = match RunningServer::start(&settings, token) {
        Ok(s) => {
            announce(&s, &settings);
            Some(s)
        }
        Err(e) => {
            eprintln!("{e}");
            None
        }
    };
    println!("{}", tr().server_console_commands());
    loop {
        if terminal {
            print!("numera> ");
            io::stdout().flush()?;
        }
        let next = runtime.block_on(async {
            tokio::select! {
                biased;
                result = &mut shutdown => result.map(|_| None),
                line = input.recv() => Ok(line),
            }
        })?;
        let Some(line) = next else {
            break;
        };
        let line = line?;
        let line = line.trim();
        if matches!(line, "quit" | "exit") {
            break;
        }
        if server.as_ref().is_some_and(RunningServer::is_finished)
            && let Err(e) = server.take().unwrap().stop()
        {
            eprintln!("{e}");
        }
        let result = (|| -> io::Result<()> {
            match line {
                "" => (),
                "help" | "?" => println!("{}", tr().server_console_commands()),
                "show" => display(&settings)?,
                "show active" | "diff" | "revert" => {
                    if let Some(server) = &server {
                        match line {
                            "show active" => display(server.settings())?,
                            "diff" => show_changes(server.settings(), &settings)?,
                            _ => {
                                settings = server.settings().clone();
                                println!("{}", tr().server_reverted());
                            }
                        }
                    } else {
                        println!("{}", tr().server_stopped());
                    }
                }
                "status" => match &server {
                    Some(s) => display(&s.stats())?,
                    None => println!("{}", tr().server_stopped()),
                },
                "start" | "restart" => {
                    if let Some(s) = &mut server {
                        if line == "start" {
                            return Err(io::Error::other(tr().server_already()));
                        }
                        s.restart(&settings, token)?;
                    } else {
                        server = Some(RunningServer::start(&settings, token)?);
                    }
                    announce(server.as_ref().unwrap(), &settings);
                }
                "stop" => {
                    if let Some(s) = server.take() {
                        s.stop()?;
                    }
                    println!("{}", tr().server_stopped());
                }
                "check" => {
                    settings.check(token)?;
                    println!("{}", tr().server_ok());
                }
                "save" | "reload" => {
                    if line == "save" {
                        settings.save(&path, owns_path)?;
                        println!("{}", tr().server_saved(path.display()));
                    } else {
                        settings = Settings::load(&path)?;
                        settings.require_token |= token.is_some();
                        display(&settings)?;
                    }
                    owns_path = true;
                }
                s if s.starts_with("save ") => {
                    let new = PathBuf::from(s[5..].trim());
                    settings.save(&new, false)?;
                    path = new;
                    owns_path = true;
                    println!("{}", tr().server_saved(path.display()));
                }
                s if s.starts_with("load ") => {
                    let new = PathBuf::from(s[5..].trim());
                    settings = Settings::load(&new)?;
                    settings.require_token |= token.is_some();
                    path = new;
                    owns_path = true;
                    display(&settings)?;
                }
                s if s.starts_with("set ") => {
                    set(&mut settings, s[4..].trim())?;
                    settings.require_token |= token.is_some();
                    if terminal && server.as_ref().is_some_and(|s| s.settings() != &settings) {
                        println!("{}", tr().server_changed());
                    }
                }
                _ => return Err(io::Error::other(tr().server_console_bad())),
            }
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{e}");
        }
    }
    if let Some(s) = server {
        s.stop()?;
    }
    Ok(())
}

async fn shutdown_signal() -> io::Result<()> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}

fn serve(settings: &Settings, token: Option<&str>) -> io::Result<()> {
    let server = RunningServer::start(settings, token)?;
    announce(&server, settings);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        tokio::select! {
            result = shutdown_signal() => result,
            _ = async { while !server.is_finished() { tokio::time::sleep(Duration::from_millis(250)).await; } } => Ok(()),
        }
    })?;
    server.stop()
}

fn run() -> io::Result<()> {
    let mut cli = Cli::parse();
    if let Some(Action::Token { path }) = &cli.command {
        create_token_file(path)?;
        println!("{}", tr().server_saved(path.display()));
        return Ok(());
    }
    if cli.config.is_none() {
        cli.config = env::var_os("NUMERA_CONFIG").map(PathBuf::from);
    }
    let mut settings = cli.settings()?;
    let token = variable("NUMERA_TOKEN")?;
    // A saved session must fail closed if the environment secret disappears.
    settings.require_token |= token.is_some();
    // Keep service and redirected invocations free of prompts. A terminal
    // can administer the default instance without having to relaunch it.
    let default =
        if io::stdin().is_terminal() && io::stdout().is_terminal() && io::stderr().is_terminal() {
            Action::Console
        } else {
            Action::Serve
        };
    match cli.command.as_ref().unwrap_or(&default) {
        Action::Serve => serve(&settings, token.as_deref()),
        Action::Console => console(&cli, settings, token.as_deref()),
        Action::Show => display(&settings),
        Action::Check => {
            settings.check(token.as_deref())?;
            println!("{}", tr().server_ok());
            Ok(())
        }
        Action::Init => {
            settings.save(&cli.path(), false)?;
            println!("{}", tr().server_saved(cli.path().display()));
            Ok(())
        }
        #[cfg(feature = "gui")]
        Action::Gui => numera::gui::run_server(settings, token, cli.ui_language)
            .map_err(|e| io::Error::other(e.to_string())),
        Action::Token { .. } => unreachable!(),
    }
}

fn main() -> ExitCode {
    match common::interface_language().with_current(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("numera-http: {e}");
            ExitCode::from(2)
        }
    }
}
