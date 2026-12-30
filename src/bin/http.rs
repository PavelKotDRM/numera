use std::{env, net::SocketAddr};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bind: SocketAddr = env::var("NUMERA_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8787".into())
        .parse()?;
    let token = match env::var("NUMERA_TOKEN") {
        Ok(t) => Some(t),
        Err(env::VarError::NotPresent) => None,
        Err(e) => return Err(e.into()),
    };
    let app = numera::http::router(bind, token)?;
    let socket = tokio::net::TcpListener::bind(bind).await?;
    eprintln!(
        "Numera {} · http://{}",
        numera::RULES_VERSION,
        socket.local_addr()?
    );
    axum::serve(socket, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
