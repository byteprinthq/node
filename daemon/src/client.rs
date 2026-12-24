//! Questions over https (and over a local socket to Caddy). Small on purpose: one request, one answer.
use crate::{
    jobs::random_id,
    now,
    outside::Outside,
    problem::{Result, problem},
    tls::Identity,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request, Response, Uri, body::Incoming, header};
use hyper_util::rt::TokioIo;
use rustls::{ClientConfig, RootCertStore, crypto::CryptoProvider, pki_types::ServerName};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;

pub const NAME: &str = concat!("Byteprint-Node/", env!("CARGO_PKG_VERSION"));

/// Two crates bring cryptography; everything here uses ring.
pub fn cryptography() -> Arc<CryptoProvider> {
    #[allow(deprecated)]
    Arc::new(rustls::crypto::ring::default_provider())
}

pub fn trusted() -> ClientConfig {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    ClientConfig::builder_with_provider(cryptography()).with_safe_default_protocol_versions().expect("ring has all versions").with_root_certificates(roots).with_no_client_auth()
}

pub fn server_name(host: &str) -> Result<ServerName<'static>> {
    ServerName::try_from(host.trim_start_matches('[').trim_end_matches(']').to_owned()).map_err(|_| problem("address", "This is not a complete address."))
}

/// Sends one request over a connection that is there already.
pub async fn send(stream: impl AsyncRead + AsyncWrite + Unpin + Send + 'static, request: Request<Full<Bytes>>) -> Result<Response<Incoming>> {
    let failed = |error: hyper::Error| problem("no_connection", error.to_string());
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.map_err(failed)?;
    tokio::spawn(connection);
    tokio::time::timeout(Duration::from_secs(60), sender.send_request(request)).await.map_err(|_| problem("too_slow", "No answer in time."))?.map_err(failed)
}

pub fn parts(uri: &Uri) -> Result<(String, u16)> {
    let host = uri.host().filter(|_| uri.authority().is_some_and(|authority| !authority.as_str().contains('@')));
    let host = host.ok_or_else(|| problem("address", "This is not a complete address."))?;
    Ok((host.to_owned(), uri.port_u16().unwrap_or(if uri.scheme_str() == Some("http") { 80 } else { 443 })))
}

fn request(uri: &Uri, method: &str, extra: &[(header::HeaderName, String)], body: Bytes) -> Result<Request<Full<Bytes>>> {
    let path = uri.path_and_query().map_or("/", |path| path.as_str());
    let host = uri.authority().map_or("", |authority| authority.as_str());
    let mut request = Request::builder().method(method).uri(path).header(header::HOST, host).header(header::USER_AGENT, NAME);
    for (name, value) in extra {
        request = request.header(name, value);
    }
    request.body(Full::new(body)).map_err(|error| problem("address", error.to_string()))
}

/// To a program on this machine that listens on a socket.
pub fn local(path: &str, body: Vec<u8>) -> Result<Request<Full<Bytes>>> {
    let request = Request::post(path).header(header::HOST, "127.0.0.1").header(header::CONTENT_TYPE, "application/json").body(Full::new(body.into()));
    request.map_err(|error| problem("inside", error.to_string()))
}

/// Fetches an address a person typed. Https only, every address on the way is checked.
pub async fn get(outside: &Outside, address: &str, extra: &[(header::HeaderName, String)]) -> Result<Response<Incoming>> {
    let mut uri: Uri = address.parse().map_err(|_| problem("address", "This is not a complete address."))?;
    let tls = TlsConnector::from(Arc::new(trusted()));
    for _ in 0..6 {
        if uri.scheme_str() != Some("https") {
            return Err(problem("address", "Only https addresses can be used."));
        }
        let (host, port) = parts(&uri)?;
        let stream = outside.connect(&host, port).await?;
        let stream = tokio::time::timeout(Duration::from_secs(15), tls.connect(server_name(&host)?, stream))
            .await
            .map_err(|_| problem("too_slow", "No answer in time."))?
            .map_err(|error| problem("certificate", error.to_string()))?;
        let answer = send(stream, request(&uri, "GET", extra, Bytes::new())?).await?;
        if !answer.status().is_redirection() {
            return Ok(answer);
        }
        let to = answer.headers().get(header::LOCATION).and_then(|to| to.to_str().ok()).ok_or_else(|| problem("no_connection", "Sent on without an address."))?;
        uri = follow(&uri, to)?;
    }
    Err(problem("no_connection", "Sent on too often."))
}

fn follow(from: &Uri, to: &str) -> Result<Uri> {
    let whole = if to.contains("://") {
        to.to_owned()
    } else if let Some(rest) = to.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        let base = from.authority().map_or("", |authority| authority.as_str());
        if to.starts_with('/') { format!("https://{base}{to}") } else { format!("https://{base}{}/{to}", from.path().rsplit_once('/').map_or("", |(folder, _)| folder)) }
    };
    whole.split('#').next().unwrap_or("").parse().map_err(|_| problem("address", "Sent on to something that is no address."))
}

pub async fn small_body(answer: Response<Incoming>, most: usize) -> Result<Bytes> {
    let body = tokio::time::timeout(Duration::from_secs(60), Limited::new(answer.into_body(), most).collect()).await;
    body.map_err(|_| problem("too_slow", "No answer in time."))?.map(http_body_util::Collected::to_bytes).map_err(|error| problem("no_connection", error.to_string()))
}

/// Asks the panel this program is paired with. Signed with the key it knows from the pairing, once, for a minute.
pub async fn ask_panel(panel: &str, identity: &Identity, what: &str, mut question: Value, limit: Duration) -> Result<(u16, Bytes)> {
    question["for"] = json!(what);
    question["time"] = json!(now());
    question["once"] = json!(random_id());
    let body = question.to_string().into_bytes();
    let signed = json!({ "question": STANDARD.encode(&body), "key": identity.public(), "signature": identity.sign(&body)? });
    // Whoever paired without https has said so then.
    let address = format!("{panel}/extensions/node/{what}");
    let asked = post_to_panel(&address, signed.to_string().into_bytes(), panel.starts_with("http://"));
    tokio::time::timeout(limit, asked).await.map_err(|_| problem("too_slow", "The panel did not answer in time."))?
}

/// The panel, whose address the owner of the machine typed. Plain http only to this machine, or when told so.
pub async fn post_to_panel(address: &str, body: Vec<u8>, plain_is_fine: bool) -> Result<(u16, Bytes)> {
    let uri: Uri = address.parse().map_err(|_| problem("address", "This is not a complete address."))?;
    let (host, port) = parts(&uri)?;
    let extra = [(header::CONTENT_TYPE, "application/json".to_owned()), (header::ACCEPT, "application/json".to_owned())];
    let request = request(&uri, "POST", &extra, body.into())?;
    let stream = TcpStream::connect((host.trim_start_matches('[').trim_end_matches(']'), port)).await.map_err(|error| problem("no_connection", format!("{address}: {error}")))?;
    let answer = match uri.scheme_str() {
        Some("https") => {
            let stream = TlsConnector::from(Arc::new(trusted())).connect(server_name(&host)?, stream).await.map_err(|error| problem("certificate", error.to_string()))?;
            send(stream, request).await?
        }
        Some("http") if plain_is_fine || stream.peer_addr()?.ip().is_loopback() => send(stream, request).await?,
        _ => return Err(problem("address", "The panel has no https. Without it somebody on the way can take over this node. If you are sure, add --plain-http.")),
    };
    Ok((answer.status().as_u16(), small_body(answer, 64 * 1024).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sent_on() {
        let from: Uri = "https://a.example/x/y?z".parse().unwrap();
        for (to, whole) in [("/b", "https://a.example/b"), ("c", "https://a.example/x/c"), ("//b.example/d#e", "https://b.example/d"), ("http://b.example/", "http://b.example/")] {
            assert_eq!(follow(&from, to).unwrap().to_string(), whole);
        }
        assert!(parts(&"https://user:word@a.example/".parse().unwrap()).is_err());
    }

    #[tokio::test]
    async fn no_way_inside() {
        let outside = Outside::default();
        assert_eq!(get(&outside, "http://example.com/", &[]).await.unwrap_err().code, "address");
        assert_eq!(get(&outside, "https://127.0.0.1/", &[]).await.unwrap_err().code, "address_private");
        assert_eq!(get(&outside, "file:///etc/passwd", &[]).await.unwrap_err().code, "address");
        assert_eq!(get(&outside, "https://a@127.0.0.1/", &[]).await.unwrap_err().code, "address");
    }
}
