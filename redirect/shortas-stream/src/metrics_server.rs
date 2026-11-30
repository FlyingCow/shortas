//! Serves Prometheus metrics and a health check.

use std::{convert::Infallible, net::SocketAddr};

use anyhow::Result;
use http_body_util::Full;
use hyper::{body::Bytes, server::conn::http1, service::service_fn, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use prometheus::{Encoder, TextEncoder};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

async fn handle(req: Request<hyper::body::Incoming>) -> Result<Response<Full<Bytes>>, Infallible> {
    let (status, content_type, body) = match req.uri().path() {
        "/metrics" => {
            let mut text = Vec::new();
            match TextEncoder::new().encode(&prometheus::gather(), &mut text) {
                Ok(()) => (StatusCode::OK, "text/plain; version=0.0.4; charset=utf-8", text),
                Err(e) => {
                    tracing::error!("Failed to encode metrics: {e}");
                    (StatusCode::INTERNAL_SERVER_ERROR, "text/plain", b"Failed to encode metrics".to_vec())
                }
            }
        }
        // The process exits when any of its tasks stops, so answering is
        // enough to be healthy.
        "/health" => (StatusCode::OK, "application/json", br#"{"status":"healthy"}"#.to_vec()),
        _ => (StatusCode::NOT_FOUND, "text/plain", b"Not Found".to_vec()),
    };
    Ok(Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .body(Full::new(Bytes::from(body)))
        .unwrap())
}

/// Serves until cancelled.
pub async fn serve(port: u16, token: CancellationToken) -> Result<()> {
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(addr).await?;
    tracing::info!("Metrics server listening on http://{addr}");
    loop {
        tokio::select! {
            _ = token.cancelled() => return Ok(()),
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    tokio::spawn(async move {
                        let io = TokioIo::new(stream);
                        if let Err(e) = http1::Builder::new().serve_connection(io, service_fn(handle)).await {
                            tracing::error!("Error serving connection: {e:?}");
                        }
                    });
                }
                Err(e) => tracing::error!("Failed to accept connection: {e}"),
            }
        }
    }
}
