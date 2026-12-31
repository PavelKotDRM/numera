//! Shared configuration for the desktop server and numera-http.
//! Never serialize a credential, even when showing or saving effective settings.
use super::{Gate, limits};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read, Write},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        self, RootCertStore, ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
        server::WebPkiClientVerifier,
    },
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub bind: Option<SocketAddr>,
    pub tcp_bind: Option<SocketAddr>,
    pub local: Option<PathBuf>,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    pub tls_client_ca: Option<PathBuf>,
    pub token_file: Option<PathBuf>,
    pub require_token: bool,
    pub ws_origins: Vec<String>,
    pub websocket: bool,
    pub json_rpc: bool,
    pub grpc: bool,
    pub batch: bool,
    pub rate_per_minute: usize,
    pub max_in_flight: usize,
    pub max_connections: usize,
    pub idle_seconds: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            bind: Some(([127, 0, 0, 1], 8787).into()),
            tcp_bind: None,
            local: None,
            tls_cert: None,
            tls_key: None,
            tls_client_ca: None,
            token_file: None,
            require_token: false,
            ws_origins: Vec::new(),
            websocket: true,
            json_rpc: true,
            grpc: true,
            batch: true,
            rate_per_minute: limits::RATE,
            max_in_flight: limits::IN_FLIGHT,
            max_connections: limits::CONNECTIONS,
            idle_seconds: limits::IDLE_SECONDS,
        }
    }
}

pub(super) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn read_text(path: &Path, max: usize) -> io::Result<String> {
    let mut buffer = String::new();
    fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_string(&mut buffer)?;
    if buffer.len() > max {
        return Err(invalid("File exceeds size limit"));
    }
    Ok(buffer)
}

#[derive(Clone)]
pub(super) struct Prepared {
    pub gate: Arc<Gate>,
    pub https: Option<TlsAcceptor>,
    pub tls_tcp: Option<TlsAcceptor>,
}

impl Settings {
    /// Resolve file paths relative to the config file, independent of the working directory.
    pub fn load(path: &Path) -> io::Result<Self> {
        let data = read_text(path, 64 * 1024)?;
        let mut settings: Self = serde_json::from_str(&data).map_err(|e| invalid(e.to_string()))?;
        let path = std::path::absolute(path)?;
        if let Some(dir) = path.parent() {
            settings.resolve_paths(dir);
        }
        Ok(settings)
    }

    fn resolve_paths(&mut self, dir: &Path) {
        for p in [
            &mut self.tls_cert,
            &mut self.tls_key,
            &mut self.tls_client_ca,
            &mut self.token_file,
        ]
        .into_iter()
        .flatten()
        {
            if p.is_relative() {
                *p = dir.join(&*p);
            }
        }
    }

    /// Write a complete file atomically. New configurations do not replace existing files.
    pub fn save(&self, path: &Path, replace: bool) -> io::Result<()> {
        let path = std::path::absolute(path)?;
        let dir = path.parent().ok_or_else(|| invalid("config"))?;
        let mut settings = self.clone();
        settings.resolve_paths(&env::current_dir()?);
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut tmp, &settings)?;
        writeln!(tmp)?;
        tmp.as_file().sync_all()?;
        if replace {
            tmp.persist(path)?;
        } else {
            tmp.persist_noclobber(path)?;
        }
        Ok(())
    }

    /// Environment overrides are explicit. An empty or malformed address is an error.
    pub fn apply_env(&mut self) -> io::Result<()> {
        for (name, value) in [
            ("NUMERA_BIND", &mut self.bind),
            ("NUMERA_TCP_BIND", &mut self.tcp_bind),
        ] {
            if let Some(s) = variable(name)? {
                *value = address(&s).map_err(|_| invalid(name))?;
            }
        }
        for (name, value) in [
            ("NUMERA_LOCAL", &mut self.local),
            ("NUMERA_TLS_CERT", &mut self.tls_cert),
            ("NUMERA_TLS_KEY", &mut self.tls_key),
            ("NUMERA_TLS_CLIENT_CA", &mut self.tls_client_ca),
            ("NUMERA_TOKEN_FILE", &mut self.token_file),
        ] {
            if let Some(p) = env::var_os(name) {
                if p.is_empty() {
                    return Err(invalid(name));
                }
                *value = Some(p.into());
            }
        }
        if let Some(s) = variable("NUMERA_WS_ORIGINS")? {
            self.ws_origins = s.split(',').map(|s| s.trim().to_owned()).collect();
        }
        Ok(())
    }

    pub fn external(&self) -> bool {
        [self.bind, self.tcp_bind]
            .into_iter()
            .flatten()
            .any(|a| !a.ip().is_loopback())
    }

    /// Validate credentials, certificate chain/key compatibility and limits without binding.
    pub fn check(&self, token: Option<&str>) -> io::Result<()> {
        self.prepare(token).map(drop)
    }

    pub(super) fn prepare(&self, token: Option<&str>) -> io::Result<Prepared> {
        if self.bind.is_none() && self.tcp_bind.is_none() && self.local.is_none() {
            return Err(invalid(crate::tr().server_no_address()));
        }
        if self
            .bind
            .is_some_and(|s| s.port() != 0 && Some(s) == self.tcp_bind)
        {
            return Err(invalid(crate::tr().server_same_address()));
        }
        if let Some(path) = &self.local {
            #[cfg(unix)]
            if !path.is_absolute() {
                return Err(invalid(crate::tr().server_local_unix()));
            }
            #[cfg(windows)]
            if !path
                .to_str()
                .and_then(|s| s.strip_prefix(r"\\.\pipe\"))
                .is_some_and(|name| !name.is_empty() && !name.contains(['\\', '/', '\0']))
            {
                return Err(invalid(crate::tr().server_local_windows()));
            }
        }
        for (key, value, max) in [
            ("rate_per_minute", self.rate_per_minute as u64, 1_000_000),
            ("max_in_flight", self.max_in_flight as u64, 256),
            ("max_connections", self.max_connections as u64, 4096),
            ("idle_seconds", self.idle_seconds, 3600),
        ] {
            if !(1..=max).contains(&value) {
                return Err(invalid(crate::tr().server_range(key, max)));
            }
        }
        for origin in &self.ws_origins {
            let uri = origin
                .parse::<axum::http::Uri>()
                .map_err(|_| invalid("ws_origins"))?;
            if !matches!(uri.scheme_str(), Some("http" | "https"))
                || uri
                    .authority()
                    .is_none_or(|a| a.as_str().contains(['@', '*']))
                || uri.query().is_some()
                || uri.path() != "/"
                || origin.ends_with('/')
            {
                return Err(invalid(crate::tr().server_origin()));
            }
        }
        let secret = match (&self.token_file, token) {
            (Some(_), Some(_)) => return Err(invalid(crate::tr().server_two_tokens())),
            (Some(path), None) => Some(
                read_text(path, 258)
                    .map_err(|e| invalid(format!("token_file: {e}")))?
                    .trim_end_matches(['\r', '\n'])
                    .to_owned(),
            ),
            (None, token) => token.map(str::to_owned),
        };
        let gate = Gate::new(self, secret).map_err(|e| invalid(e.message))?;
        let tls = match (&self.tls_cert, &self.tls_key) {
            (Some(cert), Some(key)) => Some(tls_config(cert, key, self.tls_client_ca.as_deref())?),
            (None, None) if self.tls_client_ca.is_none() => None,
            _ => return Err(invalid(crate::tr().server_tls_pair())),
        };
        if tls.is_none() && self.tcp_bind.is_some_and(|a| !a.ip().is_loopback()) {
            return Err(invalid(crate::tr().server_tcp_tls()));
        }
        let tls_tcp = tls.clone().map(|t| TlsAcceptor::from(Arc::new(t)));
        let https = tls.map(|mut t| {
            t.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
            TlsAcceptor::from(Arc::new(t))
        });
        Ok(Prepared {
            gate,
            https,
            tls_tcp,
        })
    }
}

pub fn variable(name: &str) -> io::Result<Option<String>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(_) => Err(invalid(name)),
    }
}

pub fn address(value: &str) -> io::Result<Option<SocketAddr>> {
    if value == "off" {
        return Ok(None);
    }
    value
        .parse()
        .map(Some)
        .map_err(|_| invalid(crate::tr().server_bad_address()))
}

/// Generate a 256-bit bearer credential from the OS random source.
pub fn generate_token() -> io::Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Create a new token file without following or replacing an existing entry.
pub fn create_token_file(path: &Path) -> io::Result<()> {
    let token = generate_token()?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    writeln!(file, "{token}")?;
    file.sync_all()
}

fn tls_config(cert: &Path, key: &Path, client_ca: Option<&Path>) -> io::Result<ServerConfig> {
    let certs = |path: &Path| -> io::Result<Vec<CertificateDer<'static>>> {
        let chain = CertificateDer::pem_file_iter(path)
            .map_err(|e| invalid(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| invalid(e.to_string()))?;
        if chain.is_empty() {
            return Err(invalid("PEM certificate"));
        }
        Ok(chain)
    };
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?;
    let builder = if let Some(path) = client_ca {
        let mut roots = RootCertStore::empty();
        for certificate in certs(path).map_err(|e| invalid(format!("tls_client_ca: {e}")))? {
            roots.add(certificate).map_err(io::Error::other)?;
        }
        let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .map_err(io::Error::other)?;
        builder.with_client_cert_verifier(verifier)
    } else {
        builder.with_no_client_auth()
    };
    let chain = certs(cert).map_err(|e| invalid(format!("tls_cert: {e}")))?;
    let private =
        PrivateKeyDer::from_pem_file(key).map_err(|e| invalid(format!("tls_key: {e}")))?;
    builder
        .with_single_cert(chain, private)
        .map_err(io::Error::other)
}
