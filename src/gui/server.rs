//! Server management runs on a separate page. The conversion draft and its
//! dictionaries are independent of all network sessions.
use super::{Desktop, theme::*};
use crate::{
    http::{self, RunningServer, Settings},
    tr,
};
use eframe::egui::*;
use std::{io, path::PathBuf, thread::JoinHandle, time::Duration};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Network,
    Security,
    Limits,
}

#[derive(Clone, Copy)]
enum Action {
    Check,
    Apply,
    Stop,
}

type ResultState = (Option<RunningServer>, Action, io::Result<()>);

struct Draft {
    settings: Settings,
    http: bool,
    bind: String,
    tcp: bool,
    tcp_bind: String,
    ipc: bool,
    local: String,
    tls: bool,
    cert: String,
    key: String,
    ca: String,
    secret: String,
    token_file: String,
    origins: String,
}

fn path(text: &str) -> Option<PathBuf> {
    (!text.trim().is_empty()).then(|| PathBuf::from(text.trim()))
}

impl Draft {
    fn new(mut settings: Settings, token: Option<String>) -> Self {
        settings.require_token |= token.is_some();
        let show = |s: &Option<PathBuf>| {
            s.as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        };
        Self {
            http: settings.bind.is_some(),
            bind: settings
                .bind
                .map(|a| a.to_string())
                .unwrap_or_else(|| "127.0.0.1:8787".into()),
            tcp: settings.tcp_bind.is_some(),
            tcp_bind: settings
                .tcp_bind
                .map(|a| a.to_string())
                .unwrap_or_else(|| "127.0.0.1:8788".into()),
            ipc: settings.local.is_some(),
            local: show(&settings.local),
            tls: settings.tls_cert.is_some()
                || settings.tls_key.is_some()
                || settings.tls_client_ca.is_some(),
            cert: show(&settings.tls_cert),
            key: show(&settings.tls_key),
            ca: show(&settings.tls_client_ca),
            secret: token.unwrap_or_default(),
            token_file: show(&settings.token_file),
            origins: settings.ws_origins.join(", "),
            settings,
        }
    }

    fn settings(&self) -> io::Result<Settings> {
        let address = |value: &str| {
            value
                .trim()
                .parse()
                .map_err(|_| io::Error::other(tr().server_bad_address()))
        };
        let mut s = self.settings.clone();
        s.bind = self.http.then(|| address(&self.bind)).transpose()?;
        s.tcp_bind = self.tcp.then(|| address(&self.tcp_bind)).transpose()?;
        s.local = self.ipc.then(|| PathBuf::from(self.local.trim()));
        if self.tls {
            s.tls_cert = path(&self.cert);
            s.tls_key = path(&self.key);
            s.tls_client_ca = path(&self.ca);
            if s.tls_cert.is_none() || s.tls_key.is_none() {
                return Err(io::Error::other(tr().server_tls_pair()));
            }
        } else {
            s.tls_cert = None;
            s.tls_key = None;
            s.tls_client_ca = None;
        }
        s.token_file = path(&self.token_file);
        s.require_token |= !self.secret.is_empty();
        s.ws_origins = self
            .origins
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        Ok(s)
    }
}

pub(super) struct Panel {
    draft: Draft,
    page: Page,
    running: Option<RunningServer>,
    job: Option<JoinHandle<ResultState>>,
    note: Option<Result<String, String>>,
    changed: bool,
}

impl Panel {
    pub(super) fn new(settings: Settings, token: Option<String>) -> Self {
        Self {
            draft: Draft::new(settings, token),
            page: Page::default(),
            running: None,
            job: None,
            note: None,
            changed: false,
        }
    }

    fn environment() -> Self {
        let load = || -> io::Result<Self> {
            let mut s = std::env::var_os("NUMERA_CONFIG")
                .map(|p| Settings::load(std::path::Path::new(&p)))
                .transpose()?
                .unwrap_or_default();
            s.apply_env()?;
            Ok(Self::new(s, http::variable("NUMERA_TOKEN")?))
        };
        load().unwrap_or_else(|e| {
            let mut panel = Self::new(
                Settings {
                    bind: None,
                    ..Settings::default()
                },
                None,
            );
            panel.note = Some(Err(e.to_string()));
            panel
        })
    }

    fn begin(&mut self, action: Action) {
        if self.job.is_some() {
            return;
        }
        let settings = self.draft.settings();
        let secret = (!self.draft.secret.is_empty()).then(|| self.draft.secret.clone());
        let mut running = self.running.take();
        let t = tr();
        self.note = None;
        self.job = Some(std::thread::spawn(move || {
            let result = t.with_current(|| -> io::Result<()> {
                match action {
                    Action::Check => settings?.check(secret.as_deref()),
                    Action::Apply => {
                        let settings = settings?;
                        if let Some(server) = running.as_mut() {
                            server.restart(&settings, secret.as_deref())?;
                        } else {
                            running = Some(RunningServer::start(&settings, secret.as_deref())?);
                        }
                        Ok(())
                    }
                    Action::Stop => {
                        if let Some(server) = running.take() {
                            server.stop()?;
                        }
                        Ok(())
                    }
                }
            });
            (running, action, result)
        }));
    }

    fn poll(&mut self, ctx: &Context) {
        if self.job.as_ref().is_some_and(JoinHandle::is_finished) {
            let result = self.job.take().unwrap().join();
            match result {
                Ok((running, action, result)) => {
                    self.running = running;
                    self.note = match result {
                        Ok(()) if matches!(action, Action::Check) => {
                            Some(Ok(tr().server_ok().into()))
                        }
                        Ok(()) => {
                            self.changed = false;
                            None
                        }
                        Err(e) => Some(Err(e.to_string())),
                    };
                }
                Err(_) => self.note = Some(Err(tr().server_open_error().into())),
            }
        }
        if self
            .running
            .as_ref()
            .is_some_and(RunningServer::is_finished)
        {
            let result = self.running.take().unwrap().stop();
            self.note = Some(Err(result
                .err()
                .map(|e| e.to_string())
                .unwrap_or_else(|| tr().server_stopped().into())));
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        } else if self.running.is_some() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn revert(&mut self) {
        if let Some(server) = &self.running {
            self.draft = Draft::new(
                server.settings().clone(),
                server.session_token().map(str::to_owned),
            );
            self.changed = false;
            self.note = None;
        }
    }

    fn load(&mut self) {
        if let Some(file) = rfd::FileDialog::new()
            .set_title(tr().server_open())
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            match Settings::load(&file) {
                Ok(settings) => {
                    self.draft = Draft::new(settings, None);
                    self.changed = true;
                    self.note = Some(Ok(tr().server_load_ok().into()));
                }
                Err(e) => self.note = Some(Err(e.to_string())),
            }
        }
    }

    fn save(&mut self) {
        let settings = match self.draft.settings() {
            Ok(settings) => settings,
            Err(e) => {
                self.note = Some(Err(e.to_string()));
                return;
            }
        };
        if let Some(file) = rfd::FileDialog::new()
            .set_title(tr().server_save())
            .set_file_name("numera-server.json")
            .add_filter("JSON", &["json"])
            .save_file()
        {
            self.note = Some(
                settings
                    .save(&file, true)
                    .map(|()| tr().server_saved(file.display()))
                    .map_err(|e| e.to_string()),
            );
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let t = tr();
        let live = self.running.is_some();
        let working = self.job.is_some();
        ui.spacing_mut().item_spacing.y = 10.;
        surface(p, p.panel).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(t.server_title(), 23., p.ink));
                if working {
                    ui.spinner();
                    ui.label(t.server_progress());
                } else {
                    let status = if live {
                        t.server_ready()
                    } else {
                        t.server_stopped()
                    };
                    ui.label(bold(status, 15., if live { p.accent } else { p.muted }));
                    let apply = if live {
                        t.server_restart()
                    } else {
                        t.server_start()
                    };
                    if ui
                        .add(
                            Button::new(bold(apply, 15., WHITE))
                                .fill(ACTION)
                                .corner_radius(8)
                                .min_size(vec2(96., 34.)),
                        )
                        .clicked()
                    {
                        self.begin(Action::Apply);
                    }
                    if live && ui.button(t.server_stop()).clicked() {
                        self.begin(Action::Stop);
                    }
                    if ui.button(t.server_check()).clicked() {
                        self.begin(Action::Check);
                    }
                }
            });
            if let Some(server) = self.running.as_ref() {
                let stat = server.stats();
                ui.label(text(
                    if stat.authenticated {
                        t.server_access_on()
                    } else {
                        t.server_access_off()
                    },
                    14.,
                    p.muted,
                ));
                for ep in stat.endpoints {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button(t.copy()).clicked() {
                            ui.ctx().copy_text(ep.clone());
                        }
                        ui.label(text(ep, 15., p.ink));
                    });
                }
                ui.separator();
                let secs = stat.uptime_seconds;
                let values = [
                    (
                        t.server_uptime(),
                        format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
                    ),
                    (t.server_calls(), stat.calls.to_string()),
                    (t.server_live(), stat.connections.to_string()),
                    (t.server_busy(), stat.active.to_string()),
                    (t.server_rejected(), stat.unauthorized.to_string()),
                    (t.server_throttled(), stat.limited.to_string()),
                ];
                let count = if ui.available_width() > 840. {
                    6
                } else if ui.available_width() > 520. {
                    3
                } else {
                    2
                };
                for row in values.chunks(count) {
                    ui.columns(count, |cols| {
                        for (col, (name, value)) in cols.iter_mut().zip(row) {
                            col.spacing_mut().item_spacing.y = 3.;
                            col.label(text(*name, 13., p.muted));
                            col.label(bold(value, 18., p.ink));
                        }
                    });
                }
            }
            if self.changed && live {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text(t.server_changed(), 14., p.accent));
                    if ui.button(t.server_revert()).clicked() {
                        self.revert();
                    }
                });
            } else if !working {
                ui.label(text(
                    if live {
                        t.server_running_hint()
                    } else {
                        t.server_off_hint()
                    },
                    14.,
                    p.muted,
                ));
            }
            if let Some(note) = &self.note {
                match note {
                    Ok(msg) => {
                        ui.label(text(msg, 14., p.accent));
                    }
                    Err(msg) => {
                        ui.label(bold(msg, 14., p.alert));
                    }
                }
            }
        });
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                segment(
                    ui,
                    &mut self.page,
                    &[
                        (Page::Network, t.server_network()),
                        (Page::Security, t.server_security()),
                        (Page::Limits, t.server_limits()),
                    ],
                    115.,
                );
                if link(ui, t.server_open()) {
                    self.load();
                }
                if link(ui, t.server_save()) {
                    self.save();
                }
            });
            surface(p, p.panel).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let changed = match self.page {
                    Page::Network => self.draft.network(ui),
                    Page::Security => self.draft.security(ui),
                    Page::Limits => self.draft.limits(ui),
                };
                if changed {
                    self.changed = true;
                    self.note = None;
                }
                if self
                    .draft
                    .settings()
                    .is_ok_and(|s| s.external() && s.tls_cert.is_none())
                {
                    ui.label(bold(t.server_plain_warning(), 14., p.alert));
                }
            });
        });
    }
}

fn field(ui: &mut Ui, title: &str, value: &mut String, file: bool) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.;
        ui.label(text(title, 14., colors(ui).muted));
        ui.horizontal(|ui| {
            let width = ui.available_width() - if file { 105. } else { 0. };
            changed |= ui
                .add(
                    TextEdit::singleline(value)
                        .id_salt(title)
                        .desired_width(width.max(80.)),
                )
                .changed();
            if file
                && ui.button(tr().choose()).clicked()
                && let Some(path) = rfd::FileDialog::new().set_title(title).pick_file()
            {
                *value = path.display().to_string();
                changed = true;
            }
        });
    });
    changed
}

impl Draft {
    fn network(&mut self, ui: &mut Ui) -> bool {
        let p = colors(ui);
        let t = tr();
        let mut changed = false;
        ui.label(text(t.server_http_hint(), 14., p.muted));
        let narrow = ui.available_width() < 610.;
        let ipc_example = if cfg!(windows) {
            r"\\.\pipe\Numera"
        } else {
            "/…/numera.sock"
        };
        for (label, active, addr, hint) in [
            (
                t.server_bind(),
                &mut self.http,
                &mut self.bind,
                "127.0.0.1:8787",
            ),
            (
                t.server_tcp(),
                &mut self.tcp,
                &mut self.tcp_bind,
                "127.0.0.1:8788",
            ),
            (
                t.server_local(),
                &mut self.ipc,
                &mut self.local,
                ipc_example,
            ),
        ] {
            let form = |ui: &mut Ui| {
                let left = if narrow { ui.available_width() } else { 265. };
                changed |= ui
                    .allocate_ui(vec2(left, 26.), |ui| {
                        ui.set_width(left);
                        ui.checkbox(active, label)
                    })
                    .inner
                    .changed();
                changed |= ui
                    .add_enabled(
                        *active,
                        TextEdit::singleline(addr)
                            .id_salt(label)
                            .hint_text(hint)
                            .desired_width(ui.available_width()),
                    )
                    .changed();
            };
            if narrow {
                ui.vertical(form);
            } else {
                ui.horizontal(form);
            }
        }
        if self.ipc {
            let info = if cfg!(windows) {
                t.server_local_windows()
            } else {
                t.server_local_unix()
            };
            ui.label(text(info, 14., p.muted));
        }
        ui.separator();
        ui.label(bold(t.server_protocols(), 16., p.ink));
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(self.http, |ui| {
                changed |= ui
                    .checkbox(&mut self.settings.grpc, "gRPC / Protobuf")
                    .changed();
                changed |= ui
                    .checkbox(&mut self.settings.websocket, "WebSocket")
                    .changed();
            });
            changed |= ui
                .checkbox(&mut self.settings.json_rpc, "JSON-RPC 2.0")
                .changed();
            changed |= ui
                .add_enabled(
                    self.http || self.settings.json_rpc,
                    Checkbox::new(&mut self.settings.batch, t.server_batch_label()),
                )
                .changed();
        });
        if self.settings.websocket && self.http {
            changed |= field(ui, t.server_origins(), &mut self.origins, false);
            ui.label(text(t.server_ws_hint(), 14., p.muted));
        }
        changed
    }

    fn security(&mut self, ui: &mut Ui) -> bool {
        let p = colors(ui);
        let t = tr();
        let mut changed = ui
            .checkbox(&mut self.tls, bold(t.server_tls(), 16., p.ink))
            .changed();
        if self.tls {
            ui.label(text(t.server_tls_hint(), 14., p.muted));
            changed |= field(ui, t.server_cert(), &mut self.cert, true);
            changed |= field(ui, t.server_key(), &mut self.key, true);
            changed |= field(ui, t.server_ca(), &mut self.ca, true);
        }
        ui.separator();
        let required = !self.secret.is_empty()
            || !self.token_file.trim().is_empty()
            || self.settings().is_ok_and(|s| s.external());
        let mut require_token = required || self.settings.require_token;
        if ui
            .add_enabled(
                !required,
                Checkbox::new(&mut require_token, t.server_require()),
            )
            .changed()
        {
            self.settings.require_token = require_token;
            changed = true;
        }
        ui.label(text(t.server_token_hint(), 14., p.muted));
        changed |= field(ui, t.server_token_file(), &mut self.token_file, true);
        ui.label(text(t.server_token(), 14., p.muted));
        ui.horizontal_wrapped(|ui| {
            let width = (ui.available_width() - 230.).max(140.);
            changed |= ui
                .add(
                    TextEdit::singleline(&mut self.secret)
                        .password(true)
                        .id_salt("session-token")
                        .desired_width(width),
                )
                .changed();
            if ui
                .add_enabled(
                    self.token_file.trim().is_empty(),
                    Button::new(t.server_generate()),
                )
                .clicked()
            {
                match http::generate_token() {
                    Ok(secret) => {
                        self.secret = secret;
                        self.settings.require_token = true;
                        changed = true;
                    }
                    Err(e) => {
                        ui.colored_label(p.alert, e.to_string());
                    }
                }
            }
            if ui
                .add_enabled(!self.secret.is_empty(), Button::new(t.copy()))
                .clicked()
            {
                ui.ctx().copy_text(self.secret.clone());
            }
        });
        if !self.secret.is_empty() && !self.token_file.is_empty() {
            ui.colored_label(p.alert, t.server_two_tokens());
        }
        changed
    }

    fn limits(&mut self, ui: &mut Ui) -> bool {
        let p = colors(ui);
        let t = tr();
        let mut changed = false;
        ui.label(text(t.server_limits_hint(), 14., p.muted));
        let s = &mut self.settings;
        for (label, value, max) in [
            (t.server_rate(), &mut s.rate_per_minute, 1_000_000),
            (t.server_in_flight(), &mut s.max_in_flight, 256),
            (t.server_connections(), &mut s.max_connections, 4096),
        ] {
            ui.horizontal(|ui| {
                changed |= ui.add(DragValue::new(value).range(1..=max)).changed();
                ui.label(label);
            });
        }
        ui.horizontal(|ui| {
            changed |= ui
                .add(DragValue::new(&mut s.idle_seconds).range(1..=3600))
                .changed();
            ui.label(t.server_idle());
        });
        if link(ui, t.server_reset()) {
            let defaults = Settings::default();
            s.rate_per_minute = defaults.rate_per_minute;
            s.max_in_flight = defaults.max_in_flight;
            s.max_connections = defaults.max_connections;
            s.idle_seconds = defaults.idle_seconds;
            changed = true;
        }
        changed
    }
}

pub(super) fn help(ui: &mut Ui) {
    let t = tr();
    let p = colors(ui);
    for (heading, tip) in [
        (t.server_network(), t.server_help_start()),
        (t.server_security(), t.server_help_auth()),
        (t.server_caption(), t.server_help_apply()),
        (t.server_protocols(), t.server_help_calls()),
    ] {
        ui.label(bold(heading, 16., p.accent));
        ui.label(tip);
        ui.add_space(5.);
    }
    let command = format!(
        "numera-http console --config numera-server.json --ui-language {}",
        t.as_str()
    );
    ui.monospace(&command);
    if link(ui, t.copy()) {
        ui.ctx().copy_text(command);
    }
}

impl Desktop {
    pub(super) fn server_button(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let t = tr();
        if let Some(panel) = self.server.as_mut() {
            panel.poll(ui.ctx());
        }
        let live = self.server.as_ref().is_some_and(|s| s.running.is_some());
        let title = if self.server_open {
            t.server_back()
        } else {
            t.server_title()
        };
        let label = if live && !self.server_open {
            format!("●  {title}")
        } else {
            title.into()
        };
        if ui
            .add(
                Button::new(bold(label, 14., p.accent))
                    .fill(p.tint)
                    .stroke(Stroke::new(1., p.line))
                    .min_size(vec2(84., 34.)),
            )
            .clicked()
        {
            self.server_open = !self.server_open;
            if self.server.is_none() {
                self.server = Some(Box::new(Panel::environment()));
            }
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish(panel: &mut Panel) {
        let ctx = Context::default();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while panel.job.is_some() {
            assert!(std::time::Instant::now() < deadline);
            panel.poll(&ctx);
            std::thread::yield_now();
        }
    }

    #[test]
    fn revert_restores_the_token_path_without_copying_file_secrets_into_the_editor() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("access.token");
        http::create_token_file(&file).unwrap();
        let settings = Settings {
            bind: Some(([127, 0, 0, 1], 0).into()),
            token_file: Some(file.clone()),
            ..Settings::default()
        };
        let mut panel = Panel::new(settings, None);
        panel.begin(Action::Apply);
        finish(&mut panel);
        assert!(panel.running.as_ref().unwrap().stats().authenticated);
        panel.draft.token_file.clear();
        panel.draft.secret = http::generate_token().unwrap();
        panel.revert();
        assert!(panel.draft.secret.is_empty());
        assert_eq!(panel.draft.settings().unwrap().token_file, Some(file));
        panel.begin(Action::Stop);
        finish(&mut panel);
    }

    #[test]
    fn start_check_invalid_edit_restart_and_stop() {
        let settings = Settings {
            bind: Some(([127, 0, 0, 1], 0).into()),
            ..Settings::default()
        };
        let mut panel = Panel::new(settings, Some(http::generate_token().unwrap()));
        panel.begin(Action::Check);
        finish(&mut panel);
        assert!(panel.running.is_none());
        assert!(panel.draft.settings().unwrap().require_token);
        panel.begin(Action::Apply);
        finish(&mut panel);
        let previous = panel.running.as_ref().unwrap().endpoints().to_vec();
        let token = panel.draft.secret.clone();
        panel.draft.tls = true;
        panel.draft.secret.clear();
        panel.changed = true;
        panel.begin(Action::Apply);
        finish(&mut panel);
        assert!(matches!(panel.note, Some(Err(_))));
        assert_eq!(panel.running.as_ref().unwrap().endpoints(), previous);
        panel.revert();
        assert!(!panel.draft.tls && !panel.changed && panel.note.is_none());
        assert!(panel.draft.secret == token);
        assert_eq!(panel.running.as_ref().unwrap().endpoints(), previous);
        panel.draft.tcp = true;
        panel.draft.tcp_bind = "127.0.0.1:0".into();
        panel.begin(Action::Apply);
        finish(&mut panel);
        assert_eq!(panel.running.as_ref().unwrap().endpoints().len(), 2);
        panel.draft.bind.clear();
        panel.begin(Action::Stop);
        finish(&mut panel);
        assert!(panel.running.is_none());
    }
}
