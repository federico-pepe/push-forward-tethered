//! Requests, with their limits. The only code here that opens a connection.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::Agent;
use ureq::tls::TlsConfig;

/// Says nothing about the user or the computer.
const NAME: &str = "push-forward-tethered";
/// Catalog, or an answer of GitHub.
const SMALL: (u64, Duration) = (1 << 20, Duration::from_secs(5));
pub(crate) const DOWNLOAD: (u64, Duration) = (50 << 20, Duration::from_secs(60));

pub(crate) struct Web {
    agent: Agent,
}

pub(crate) enum Answer {
    New {
        text: String,
        etag: Option<String>,
    },
    /// The same as the one with our etag.
    Same,
    Missing,
}

pub(crate) struct Got {
    pub bytes: u64,
    /// Small letters.
    pub sha256: String,
}

#[cfg(any(windows, target_os = "macos"))]
fn tls() -> TlsConfig {
    use ureq::tls::{RootCerts, TlsProvider};
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

/// Without certificates each request fails, and says so.
// it is old only because it has no keys against quantum computers. The other one needs CMake, and GitHub
// takes both
#[allow(deprecated)]
#[cfg(not(any(windows, target_os = "macos")))]
fn tls() -> TlsConfig {
    use std::sync::Arc;
    use ureq::tls::{Certificate, RootCerts};
    let found = rustls_native_certs::load_native_certs().certs;
    let roots = found.iter().map(|c| Certificate::from_der(c).to_owned());
    TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .root_certs(RootCerts::Specific(Arc::new(roots.collect())))
        .build()
}

/// `http` is only for a server on this computer: an author tries a catalog, or our tests.
pub(crate) fn local(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("http://127.0.0.1") else {
        return false;
    };
    let port = rest.split('/').next().unwrap_or_default();
    // "127.0.0.1:80@evil.com" is a name and a password for evil.com
    let digits = |p: &str| p.bytes().all(|c| c.is_ascii_digit());
    port.is_empty() || port.strip_prefix(':').is_some_and(digits)
}

impl Web {
    /// `first`: if it is https, all others must be too, also after a redirect.
    pub fn new(first: &str) -> Web {
        let config = Agent::config_builder()
            .https_only(!local(first))
            .http_status_as_error(false)
            // from here, one could lead to http on another computer
            .max_redirects(if local(first) { 0 } else { 5 })
            .user_agent(NAME)
            .tls_config(tls());
        Web {
            agent: config.build().new_agent(),
        }
    }

    fn get(
        &self,
        address: &str,
        etag: Option<&str>,
        time: Duration,
    ) -> Result<ureq::http::Response<ureq::Body>, String> {
        if !address.starts_with("https://") && !local(address) {
            return Err(format!("{address}: not https"));
        }
        let mut ask = self.agent.get(address);
        if let Some(etag) = etag {
            ask = ask.header("If-None-Match", etag);
        }
        let ask = ask.config().timeout_global(Some(time)).build();
        ask.call().map_err(|e| format!("{address}: {e}"))
    }

    pub fn text(&self, address: &str, etag: Option<&str>) -> Result<Answer, String> {
        let (most, time) = SMALL;
        let answer = self.get(address, etag, time)?;
        let head = |name| {
            let value = answer.headers().get(name)?.to_str().ok()?;
            Some(value.to_owned())
        };
        match answer.status().as_u16() {
            200 => {}
            304 if etag.is_some() => return Ok(Answer::Same),
            404 => return Ok(Answer::Missing),
            // 60 an hour for one address of the internet
            403 | 429 if head("x-ratelimit-remaining").as_deref() == Some("0") => {
                let at = head("x-ratelimit-reset").and_then(|s| s.parse::<u64>().ok());
                let wait = at.map_or(60, |at| at.saturating_sub(now()).div_ceil(60).clamp(1, 60));
                return Err(format!(
                    "GitHub takes no more requests from here. Try again in {wait} minutes"
                ));
            }
            status => return Err(format!("{address}: the server says {status}")),
        }
        let etag = head("etag");
        let mut text = Vec::new();
        copy(answer, &mut text, most, address)?;
        let text = String::from_utf8(text).map_err(|_| format!("{address}: no text"))?;
        Ok(Answer::New { text, etag })
    }

    pub fn file(&self, address: &str, to: &mut impl Write, most: u64) -> Result<Got, String> {
        let answer = self.get(address, None, DOWNLOAD.1)?;
        match answer.status().as_u16() {
            200 => copy(answer, to, most, address),
            status => Err(format!("{address}: the server says {status}")),
        }
    }
}

fn copy(
    answer: ureq::http::Response<ureq::Body>,
    to: &mut impl Write,
    most: u64,
    address: &str,
) -> Result<Got, String> {
    let say = |e: std::io::Error| format!("{address}: {e}");
    let promised = answer.body().content_length();
    let mut body = answer.into_body().into_reader().take(most + 1);
    let (mut hash, mut bytes) = (Sha256::new(), 0);
    let mut part = vec![0; 64 << 10];
    loop {
        let n = body.read(&mut part).map_err(say)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > most {
            return Err(format!("{address}: more than {} MB", most >> 20));
        }
        hash.update(&part[..n]);
        to.write_all(&part[..n]).map_err(say)?;
    }
    if promised.is_some_and(|p| p != bytes) {
        return Err(format!("{address}: cut off after {bytes} bytes"));
    }
    let sha256 = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok(Got { bytes, sha256 })
}

/// Seconds since 1970.
pub(crate) fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs())
}
