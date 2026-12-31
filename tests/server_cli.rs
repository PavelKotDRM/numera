#![cfg(feature = "http")]
use numera::http::Settings;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_numera-http"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("NUMERA_") {
            cmd.env_remove(name);
        }
    }
    cmd
}

#[test]
fn server_cli_help_validation_and_configuration_do_not_listen_or_disclose_tokens() {
    let secret = "unprintable-test-value-1234567890";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    for (tag, text) in [
        ("ru-RU", "сервер"),
        ("en-US", "server"),
        ("zh-CN", "服务器"),
    ] {
        let out = command()
            .env("NUMERA_BIND", "bad")
            .args(["--ui-language", tag, "--help"])
            .output()
            .unwrap();
        assert!(out.status.success());
        let help = String::from_utf8(out.stdout).unwrap();
        assert!(
            help.contains(text) && help.contains("console") && help.contains("--tls-cert"),
            "{help}"
        );
    }
    let out = command()
        .arg("init")
        .arg("--config")
        .arg(&path)
        .args(["--bind", "127.0.0.1:0", "--no-grpc"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let saved = Settings::load(&path).unwrap();
    assert!(!saved.grpc);
    assert_eq!(saved.bind.unwrap().port(), 0);
    assert!(
        !command()
            .arg("init")
            .arg("--config")
            .arg(&path)
            .output()
            .unwrap()
            .status
            .success()
    );
    for name in ["show", "check"] {
        let out = command()
            .env("NUMERA_CONFIG", &path)
            .env("NUMERA_TOKEN", secret)
            .env("NUMERA_BIND", "127.0.0.1:8782")
            .args([name, "--bind", "127.0.0.1:8783"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert!(!String::from_utf8_lossy(&out.stdout).contains(secret));
        assert!(!String::from_utf8_lossy(&out.stderr).contains(secret));
        if name == "show" {
            let config: Settings = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(config.bind.unwrap().port(), 8783);
            assert!(!config.grpc);
        }
    }
    for args in [
        &["check", "--bind", "0.0.0.0:0"][..],
        &["check", "--bind", "off"],
        &["check", "--tls-cert", "missing.pem"],
        &["check", "--max-in-flight", "0"],
        &["check", "--require-token"],
        &["typo"],
    ] {
        assert!(
            !command().args(args).output().unwrap().status.success(),
            "{args:?}"
        );
    }
    let token_path = dir.path().join("token");
    assert!(
        command()
            .arg("token")
            .arg(&token_path)
            .output()
            .unwrap()
            .status
            .success()
    );
    let out = command()
        .args(["check", "--bind", "0.0.0.0:0", "--token-file"])
        .arg(&token_path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(fs::read_to_string(token_path).unwrap().trim().len(), 64);
}

#[test]
fn console_manages_a_private_process_and_only_saves_explicit_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("server.json");
    let s = Settings {
        bind: Some(([127, 0, 0, 1], 0).into()),
        ..Settings::default()
    };
    s.save(&path, false).unwrap();
    let mut child = command()
        .args(["console", "--config"])
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"status\nset max_connections 9\nset websocket false\ncheck\nsave\nset max_connections 10\nreload\nrestart\nstatus\nstop\nstatus\nstart\nquit\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(text.matches("\"uptime_seconds\"").count(), 2);
    assert!(text.contains("Stopped") && text.contains("\"max_connections\": 9"));
    let banner = String::from_utf8(out.stderr).unwrap();
    assert_eq!(banner.matches("http://127.0.0.1:").count(), 3, "{banner}");
    let s = Settings::load(&path).unwrap();
    assert_eq!(s.max_connections, 9);
    assert!(!s.websocket);
}

#[test]
fn console_compares_and_discards_edits_without_restarting_or_showing_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let secret = "local-console-test-secret-0123456789";
    let mut child = command()
        .args(["console", "--ui-language", "en-US", "--bind", "127.0.0.1:0"])
        .env("NUMERA_TOKEN", secret)
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(
        b"set --max-connections=9\nset websocket off\nset grpc on\ndiff\nshow active\nrevert\ndiff\nsave\nquit\n",
    ).unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success());
    assert!(!stdout.contains(secret) && !stderr.contains(secret));
    assert_eq!(stderr.matches("http://127.0.0.1:").count(), 1);
    let expected = serde_json::json!({
        "max_connections": {"active": 64, "draft": 9},
        "websocket": {"active": true, "draft": false}
    });
    assert!(stdout.contains(&serde_json::to_string_pretty(&expected).unwrap()));
    assert!(stdout.contains("\"max_connections\": 64"));
    assert!(stdout.contains("\n{}\n"));
    let saved = Settings::load(&dir.path().join("numera-server.json")).unwrap();
    assert_eq!(saved.max_connections, 64);
    assert!(saved.websocket && saved.require_token);
}

#[test]
fn session_tokens_are_required_after_saving_but_never_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let secret = "local-test-secret-only-1234567890";
    let cmd = || {
        let mut cmd = command();
        cmd.current_dir(dir.path())
            .env("NUMERA_TOKEN", secret)
            .args(["--bind", "127.0.0.1:0"]);
        cmd
    };
    let init = cmd()
        .args(["init", "--config", "original.json"])
        .output()
        .unwrap();
    assert!(init.status.success(), "{init:?}");
    let mut child = cmd()
        .arg("console")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(
        b"save\nset max_connections 23\nsave\nsave second file.json\nset max_connections 16\nsave\nload original.json\nset require_token false\nsave\nquit\n"
    ).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    for bytes in [&out.stdout, &out.stderr] {
        assert!(!String::from_utf8_lossy(bytes).contains(secret));
    }
    for (name, connections) in [
        ("original.json", 64),
        ("numera-server.json", 23),
        ("second file.json", 16),
    ] {
        let path = dir.path().join(name);
        assert!(!fs::read_to_string(&path).unwrap().contains(secret));
        let settings = Settings::load(&path).unwrap();
        assert!(settings.require_token);
        assert_eq!(settings.max_connections, connections);
        assert!(settings.check(None).is_err());
        settings.check(Some(secret)).unwrap();
    }
}
