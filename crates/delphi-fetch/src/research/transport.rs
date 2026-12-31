//! The one place the research job touches the network (`specs/028` §10.2): a blocking GET that never follows a redirect on its own
//! (the fetcher checks every hop against the trusted lists), caps the body, and never puts a URL or a header in an error, since a
//! search request carries the provider's key.

use std::io::Read;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct Response {
    pub status: u16,
    pub location: Option<String>,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
    /// The body was longer than the cap and was cut.
    pub truncated: bool,
}

pub trait Transport: Send + Sync {
    /// GET `url`. `Err` is a network failure (no connection, timeout, bad TLS); an HTTP error status is a normal `Response`.
    fn get(&self, url: &str, headers: &[(&str, &str)], max_bytes: usize, timeout: Duration) -> Result<Response, String>;

    /// POST a JSON `body` to `url`; the same limits as `get`. Only the keyless MCP search engine uses it.
    fn post_json(&self, _url: &str, _headers: &[(&str, &str)], _body: &str, _max_bytes: usize, _timeout: Duration) -> Result<Response, String> {
        Err("this transport cannot POST".into())
    }
}

/// The real transport. Blocking, so the job runs it on a blocking thread.
pub struct HttpTransport {
    user_agent: String,
    /// Explicit opt-in for a self-hosted service (such as Searxng on a private/loopback address).
    allow_private: bool,
    /// Opt in to environment HTTP(S)_PROXY settings (fixed public registries in `lookup`).
    respect_proxy: bool,
}

impl HttpTransport {
    pub fn new() -> Result<HttpTransport, String> {
        Self::named(concat!("delphi/", env!("CARGO_PKG_VERSION"), " (research; +https://github.com/jessevondoom/delphi)"))
    }

    /// The same client under another name, for a service that is told no more than that.
    pub fn named(user_agent: &str) -> Result<HttpTransport, String> {
        reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .user_agent(user_agent)
            .build()
            .map_err(|_| "could not set up the HTTP client".to_string())?;
        Ok(HttpTransport { user_agent: user_agent.to_string(), allow_private: false, respect_proxy: false })
    }

    /// Opt in to private/loopback addresses for an explicitly configured self-hosted service (such as Searxng).
    pub fn allow_private(mut self, allow: bool) -> Self {
        self.allow_private = allow;
        self
    }

    /// Opt in to environment HTTP(S)_PROXY settings (used only for fixed public registries in `lookup`).
    pub fn respect_proxy(mut self, allow: bool) -> Self {
        self.respect_proxy = allow;
        self
    }

    fn has_env_proxy() -> bool {
        ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
    }

    fn client_for(&self, url: &str) -> Result<reqwest::blocking::Client, String> {
        let parsed = reqwest::Url::parse(url).map_err(|_| "could not parse the URL".to_string())?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err("only http and https URLs are allowed".to_string());
        }
        if self.respect_proxy && Self::has_env_proxy() {
            return reqwest::blocking::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(&self.user_agent)
                .build()
                .map_err(|_| "could not set up the HTTP client".to_string());
        }
        let host = parsed.host_str().filter(|h| !h.is_empty()).ok_or_else(|| "the URL has no host".to_string())?;
        let port = parsed.port_or_known_default().ok_or_else(|| "the URL has no port".to_string())?;
        let ip_host = host.trim_matches(|c| c == '[' || c == ']');
        let addrs: Vec<SocketAddr> = match ip_host.parse::<IpAddr>() {
            Ok(ip) => vec![SocketAddr::new(ip, port)],
            Err(_) => (ip_host, port).to_socket_addrs().map_err(|_| "could not resolve the host".to_string())?.collect(),
        };
        if addrs.is_empty() {
            return Err("could not resolve the host".to_string());
        }
        if !self.allow_private && addrs.iter().any(|a| !delphi_sandbox::egress::is_public(a.ip())) {
            return Err("blocked private, loopback, link-local or metadata address".to_string());
        }
        reqwest::blocking::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .user_agent(&self.user_agent)
            .resolve_to_addrs(host, &addrs)
            .build()
            .map_err(|_| "could not set up the HTTP client".to_string())
    }
}

impl HttpTransport {
    fn send(&self, mut req: reqwest::blocking::RequestBuilder, headers: &[(&str, &str)], max_bytes: usize) -> Result<Response, String> {
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let resp = req.send().map_err(|e| {
            if e.is_timeout() {
                "timed out".to_string()
            } else if e.is_connect() {
                "could not connect".to_string()
            } else {
                "the request failed".to_string()
            }
        })?;
        let status = resp.status().as_u16();
        let h = |n: &str| resp.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_string);
        let (location, content_type) = (h("location"), h("content-type"));
        let mut body = Vec::new();
        let n = resp.take(max_bytes as u64 + 1).read_to_end(&mut body).map_err(|_| "the response could not be read".to_string())?;
        let truncated = n > max_bytes;
        body.truncate(max_bytes);
        Ok(Response { status, location, content_type, body, truncated })
    }
}

impl Transport for HttpTransport {
    fn get(&self, url: &str, headers: &[(&str, &str)], max_bytes: usize, timeout: Duration) -> Result<Response, String> {
        let client = self.client_for(url)?;
        self.send(client.get(url).timeout(timeout), headers, max_bytes)
    }

    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str, max_bytes: usize, timeout: Duration) -> Result<Response, String> {
        let client = self.client_for(url)?;
        self.send(client.post(url).timeout(timeout).header("Content-Type", "application/json").body(body.to_string()), headers, max_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    #[test]
    fn default_transport_blocks_private_and_loopback_addresses() {
        let t = HttpTransport::new().unwrap();
        for url in [
            "http://127.0.0.1:1/",
            "http://[::1]:1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/",
            "http://192.168.1.1/",
        ] {
            let err = t.get(url, &[], 1024, Duration::from_secs(2)).unwrap_err();
            assert!(err.contains("private, loopback, link-local or metadata"), "{url}: {err}");
        }
    }

    #[test]
    fn allow_private_permits_explicit_self_hosted_loopback() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
            }
        });
        let t = HttpTransport::new().unwrap().allow_private(true);
        let resp = t.get(&format!("http://{addr}/search"), &[], 1024, Duration::from_secs(2)).unwrap();
        handle.join().unwrap();
        assert_eq!(resp.status, 200);
        assert_eq!(resp.body, b"ok");
    }
}
