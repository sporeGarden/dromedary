//! 🐪 dromedary-core — the server loop
//!
//! Listens on :80 (redirect → HTTPS) and :443 (TLS termination).
//! Routes requests by SNI hostname to the correct backend.
//! Pure Rust. No Caddy. No Go. Gaia IS the proxy.

pub mod config;
pub mod server;
pub mod tls;

use std::net::SocketAddr;
use std::sync::Arc;

pub use config::DromedaryConfig;

/// The running Dromedary instance.
pub struct Dromedary {
    config: Arc<DromedaryConfig>,
}

impl Dromedary {
    pub fn new(config: DromedaryConfig) -> Self {
        Self {
            config: Arc::new(config),
        }
    }

    /// Start serving on :80 and :443.
    pub async fn run(&self) -> anyhow::Result<()> {
        let http_addr: SocketAddr = ([0, 0, 0, 0], self.config.http_port).into();
        let https_addr: SocketAddr = ([0, 0, 0, 0], self.config.https_port).into();

        tracing::info!(
            "🐪 Dromedary starting — {} sites, HTTP :{}, HTTPS :{}",
            self.config.sites.len(),
            self.config.http_port,
            self.config.https_port,
        );

        for site in &self.config.sites {
            tracing::info!("  📍 {} → {:?}", site.hostnames.join(", "), site.backend);
        }

        let config = self.config.clone();

        // HTTP redirect server (port 80 → HTTPS)
        let http_config = config.clone();
        let http_handle = tokio::spawn(async move {
            server::serve_http_redirect(http_addr, http_config).await
        });

        let https_cfg = config.clone();
        let https_handle = tokio::spawn(async move {
            server::serve_https(https_addr, https_cfg).await
        });
        if let Some(v6) = std::env::var("DROMEDARY_V6").ok().and_then(|s| s.parse::<std::net::Ipv6Addr>().ok()) {
            let http6 = SocketAddr::from((v6, self.config.http_port));
            let https6 = SocketAddr::from((v6, self.config.https_port));
            let c6h = config.clone();
            let c6s = config.clone();
            tokio::spawn(async move { if let Err(e) = server::serve_http_redirect(http6, c6h).await { tracing::warn!("🐪 IPv6 :80 {e}"); } });
            tokio::spawn(async move { if let Err(e) = server::serve_https(https6, c6s).await { tracing::warn!("🐪 IPv6 :443 {e}"); } });
            tracing::info!("🐪 dual-stack IPv6 {}", v6);
        }

        tokio::select! {
            res = http_handle => res??,
            res = https_handle => res??,
        }

        Ok(())
    }
}

impl std::fmt::Debug for Dromedary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dromedary")
            .field("sites", &self.config.sites.len())
            .field("http_port", &self.config.http_port)
            .field("https_port", &self.config.https_port)
            .finish()
    }
}
