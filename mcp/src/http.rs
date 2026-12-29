use crate::MailServer;
use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::any,
};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};
use std::{
    io,
    net::{Ipv4Addr, TcpListener},
    path::PathBuf,
    sync::Arc,
};
use zmail_core::{Error, Store};

pub const DEFAULT_PORT: u16 = 32782;

pub struct HttpServer {
    listener: TcpListener,
    host: String,
}

impl HttpServer {
    pub fn bind(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let host = listener.local_addr()?.to_string();
        Ok(Self { listener, host })
    }

    pub fn url(&self) -> String {
        format!("http://{}/mcp", self.host)
    }

    pub async fn serve(self, path: PathBuf) -> io::Result<()> {
        let listener = tokio::net::TcpListener::from_std(self.listener)?;
        let app = Router::new()
            .route("/mcp", any(handle))
            .with_state(Endpoint {
                host: self.host,
                path,
            });
        axum::serve(listener, app).await
    }
}

#[derive(Clone)]
struct Endpoint {
    host: String,
    path: PathBuf,
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Bearer")],
    )
        .into_response()
}

async fn handle(State(endpoint): State<Endpoint>, mut request: Request) -> Response {
    let headers = request.headers_mut();
    // Only native clients targeting this exact loopback listener can present a token.
    if headers.contains_key(header::ORIGIN)
        || headers.get(header::HOST).and_then(|v| v.to_str().ok()) != Some(endpoint.host.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if headers.get_all(header::AUTHORIZATION).iter().count() != 1 {
        return unauthorized();
    }
    let Some(value) = headers.remove(header::AUTHORIZATION) else {
        return unauthorized();
    };
    let Some((scheme, token)) = value.to_str().ok().and_then(|v| v.split_once(' ')) else {
        return unauthorized();
    };
    if !scheme.eq_ignore_ascii_case("Bearer") || token.is_empty() || token.len() > 512 {
        return unauthorized();
    }

    let path = endpoint.path;
    let token = token.to_owned();
    let auth = tokio::task::spawn_blocking(move || {
        Store::check_agent(&path, &token)?;
        Ok::<_, Error>((path, token))
    })
    .await;
    let (path, token) = match auth {
        Ok(Ok(grant)) => grant,
        Ok(Err(Error::Denied)) => return unauthorized(),
        _ => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    // One stateless request per grant. Store::agent revalidates it at tool execution.
    let server = MailServer {
        path,
        token: Arc::new(token),
        tool_router: MailServer::tool_router(),
    };
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts([endpoint.host])
        .enforce_origin_validation()
        .with_max_request_body_bytes(1024 * 1024);
    StreamableHttpService::<_, LocalSessionManager>::new(
        move || Ok(server.clone()),
        Default::default(),
        config,
    )
    .handle(request)
    .await
    .into_response()
}
