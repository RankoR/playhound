use std::{error::Error as StdError, future::Future, io::Read, pin::Pin, sync::Arc};

use flate2::read::MultiGzDecoder;
use futures_util::StreamExt;
use reqwest::{
    Method, StatusCode,
    header::{ACCEPT_ENCODING, CONTENT_ENCODING, HeaderMap, LOCATION, RETRY_AFTER},
};

use crate::{
    Error, Result,
    config::{ClientConfig, ProxyScope},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HttpRequest {
    pub method: Method,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub form: Option<Vec<(String, String)>>,
}

#[derive(Clone, Debug)]
pub(crate) struct HttpResponse {
    pub status: u16,
    pub retry_after: Option<std::time::Duration>,
    /// Target of a redirect to another host, which the client does not follow.
    pub location: Option<String>,
    pub body: String,
}

pub(crate) trait AsyncTransport: Send + Sync {
    fn execute<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>>;
}

pub(crate) type DynAsyncTransport = Arc<dyn AsyncTransport>;

/// Takes the answers from a function.
#[cfg(feature = "unstable-live-check")]
pub(crate) struct AnswerTransport<F>(pub F);

#[cfg(feature = "unstable-live-check")]
impl<F> AsyncTransport for AnswerTransport<F>
where
    F: Fn(&str, &[(String, String)], Option<&str>) -> Option<Result<(u16, String)>> + Send + Sync,
{
    fn execute<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>> {
        Box::pin(async move {
            let form = request.form.as_ref().and_then(|form| form.first());
            let form = form.map(|(_, value)| value.as_str());
            let Some(answer) = (self.0)(&request.path, &request.query, form) else {
                return std::future::pending().await;
            };
            answer.map(|(status, body)| HttpResponse {
                status,
                retry_after: None,
                location: None,
                body,
            })
        })
    }
}

pub(crate) struct ReqwestTransport {
    client: reqwest::Client,
    base_url: url::Url,
    max_response_bytes: usize,
}

impl ReqwestTransport {
    pub fn new(config: &ClientConfig) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .user_agent(concat!("playhound/", env!("CARGO_PKG_VERSION")))
            .timeout(config.request_timeout)
            .connect_timeout(config.connect_timeout)
            .danger_accept_invalid_certs(config.accept_invalid_certs)
            // Another crate of the same build may enable these features of
            // Reqwest. PlayHound unpacks every answer itself.
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .no_zstd()
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 {
                    return attempt.error("too many redirects");
                }
                if attempt.url().host_str() != Some("play.google.com") {
                    return attempt.stop();
                }
                attempt.follow()
            }));

        if !config.proxies.is_empty() || !config.use_system_proxy {
            builder = builder.no_proxy();
        }
        let mut proxies = config.proxies.iter().collect::<Vec<_>>();
        proxies.sort_by_key(|proxy| matches!(proxy.scope, ProxyScope::All));
        for proxy in proxies {
            let url = proxy.url.as_str();
            let built = match proxy.scope {
                ProxyScope::All => reqwest::Proxy::all(url),
                ProxyScope::Http => reqwest::Proxy::http(url),
                ProxyScope::Https => reqwest::Proxy::https(url),
            }
            .map_err(proxy_error)?;
            builder = builder.proxy(built);
        }
        let client = builder.build().map_err(|error| Error::Configuration {
            message: error_message(error),
        })?;
        Ok(Self {
            client,
            base_url: url::Url::parse("https://play.google.com").expect("constant URL"),
            max_response_bytes: config.max_response_bytes,
        })
    }

    fn request(&self, request: HttpRequest) -> Result<reqwest::RequestBuilder> {
        let url = self
            .base_url
            .join(&request.path)
            .map_err(|_| Error::invalid("path", "invalid request path"))?;
        let builder = self
            .client
            .request(request.method, url)
            .header(ACCEPT_ENCODING, ACCEPTED_ENCODING)
            .query(&request.query);
        Ok(match request.form {
            Some(form) => builder.form(&form),
            None => builder,
        })
    }
}

impl AsyncTransport for ReqwestTransport {
    fn execute<'a>(
        &'a self,
        request: HttpRequest,
    ) -> Pin<Box<dyn Future<Output = Result<HttpResponse>> + Send + 'a>> {
        Box::pin(async move {
            let request = self.request(request)?;
            let response = request.send().await.map_err(transport_error)?;
            read_response(response, self.max_response_bytes).await
        })
    }
}

async fn read_response(response: reqwest::Response, limit: usize) -> Result<HttpResponse> {
    let status = response.status();
    let headers = response.headers().clone();
    if let Some(length) = response.content_length()
        && length > limit as u64
    {
        return Err(Error::ResponseTooLarge { limit });
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(transport_error)?;
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err(Error::ResponseTooLarge { limit });
        }
        bytes.extend_from_slice(&chunk);
    }
    http_response(status, &headers, bytes, limit)
}

/// Builds the response from its raw parts. `limit` bounds every unpacked form of
/// the body; the caller has checked the size of the raw one.
pub(crate) fn http_response(
    status: StatusCode,
    headers: &HeaderMap,
    bytes: Vec<u8>,
    limit: usize,
) -> Result<HttpResponse> {
    // Nobody reads the body of a refusal. A damaged one must not hide the status.
    let body = if status.is_success() {
        decode_body(remove_content_encoding(headers, bytes, limit)?, limit)?
    } else {
        String::new()
    };
    Ok(HttpResponse {
        status: status.as_u16(),
        retry_after: parse_retry_after(headers.get(RETRY_AFTER)),
        location: redirect_target(headers),
        body,
    })
}

/// The only compression that PlayHound asks for and can unpack.
pub(crate) const ACCEPTED_ENCODING: &str = "gzip";

/// Removes the compression of the transfer.
fn remove_content_encoding(headers: &HeaderMap, bytes: Vec<u8>, limit: usize) -> Result<Vec<u8>> {
    let mut gzip = false;
    for value in headers.get_all(CONTENT_ENCODING) {
        match value
            .as_bytes()
            .trim_ascii()
            .to_ascii_lowercase()
            .as_slice()
        {
            b"" | b"identity" => {}
            b"gzip" | b"x-gzip" if !gzip => gzip = true,
            _ => {
                return Err(Error::unexpected(
                    "HTTP",
                    format!("unsupported content encoding {value:?}"),
                ));
            }
        }
    }
    if !gzip || bytes.is_empty() {
        return Ok(bytes);
    }
    // Like a connection that breaks off, and unlike an unknown format, this can
    // succeed on the next attempt.
    gunzip(&bytes, limit, |error| Error::Transport {
        message: format!("invalid gzip content encoding: {error}"),
    })
}

/// First bytes of a gzip file. They are never valid UTF-8, so no text body starts with them.
const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];

/// Turns a response body into text and unpacks it when it is a gzip file.
///
/// This is about files that are gzip themselves, such as the sitemaps. The
/// compression of the transfer is already removed. `limit` bounds the unpacked
/// size, so a small file cannot fill the memory.
fn decode_body(bytes: Vec<u8>, limit: usize) -> Result<String> {
    let bytes = if bytes.starts_with(&GZIP_MAGIC) {
        gunzip(&bytes, limit, |error| Error::Parse {
            operation: "HTTP",
            message: format!("invalid gzip file: {error}"),
        })?
    } else {
        bytes
    };
    String::from_utf8(bytes).map_err(|_| Error::Parse {
        operation: "HTTP",
        message: "response is not valid UTF-8".into(),
    })
}

fn gunzip(
    bytes: &[u8],
    limit: usize,
    invalid: impl FnOnce(std::io::Error) -> Error,
) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    MultiGzDecoder::new(bytes)
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut output)
        .map_err(invalid)?;
    if output.len() > limit {
        return Err(Error::ResponseTooLarge { limit });
    }
    Ok(output)
}

pub(crate) fn transport_error(error: reqwest::Error) -> Error {
    Error::Transport {
        message: error_message(error),
    }
}

pub(crate) fn proxy_error(error: reqwest::Error) -> Error {
    Error::Configuration {
        message: format!("invalid proxy configuration: {}", error_message(error)),
    }
}

/// Describes an error of Reqwest with its reason and without the URL.
///
/// Reqwest itself only tells that a request failed. The reason, such as a refused
/// connection or an invalid certificate, is in the sources of the error.
pub(crate) fn error_message(error: reqwest::Error) -> String {
    chain_message(&error.without_url())
}

/// Joins the messages of an error and all its sources, without repetitions and
/// without credentials.
pub(crate) fn chain_message(error: &(dyn StdError + 'static)) -> String {
    let mut parts: Vec<String> = Vec::new();
    for error in std::iter::successors(Some(error), |error| (*error).source()) {
        let text = error.to_string();
        // Many errors repeat their source in their own message.
        if parts.iter().any(|part| part.contains(&text)) {
            continue;
        }
        if parts.last().is_some_and(|last| text.contains(last)) {
            parts.pop();
        }
        parts.push(text);
    }
    redact_transport_error(&parts.join(": "))
}

fn redact_transport_error(message: &str) -> String {
    // reqwest normally redacts URL passwords. Avoid returning any URL-shaped detail at all.
    if message.contains('@') {
        "request failed (credential-bearing URL redacted)".into()
    } else {
        message.to_owned()
    }
}

fn parse_retry_after(value: Option<&reqwest::header::HeaderValue>) -> Option<std::time::Duration> {
    value?
        .to_str()
        .ok()?
        .parse::<u64>()
        .ok()
        .map(std::time::Duration::from_secs)
}

fn redirect_target(headers: &HeaderMap) -> Option<String> {
    headers.get(LOCATION)?.to_str().ok().map(ToOwned::to_owned)
}

/// Reports whether a redirect leads to the page where Google asks a blocked
/// caller to solve a captcha, such as `https://www.google.com/sorry/index`. Only
/// the path counts, because Google has the page on several hosts.
fn leads_to_block_page(location: &str) -> bool {
    url::Url::parse(location).is_ok_and(|url| url.path().starts_with("/sorry/"))
}

pub(crate) fn classify(response: HttpResponse) -> Result<String> {
    match StatusCode::from_u16(response.status).ok() {
        Some(status) if status.is_success() => Ok(response.body),
        Some(status)
            if status.is_redirection()
                && response
                    .location
                    .as_deref()
                    .is_some_and(leads_to_block_page) =>
        {
            Err(Error::RateLimited {
                retry_after: response.retry_after,
            })
        }
        Some(StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE) => {
            Err(Error::RateLimited {
                retry_after: response.retry_after,
            })
        }
        _ => Err(Error::HttpStatus {
            status: response.status,
        }),
    }
}

#[cfg(test)]
#[path = "../tests/support/transport.rs"]
pub(crate) mod test_support;

#[cfg(test)]
#[path = "../tests/unit/transport.rs"]
mod tests;
