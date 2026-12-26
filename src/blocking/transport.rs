use std::io::Read;

use reqwest::header::RETRY_AFTER;

use crate::{
    Error, Result,
    config::{ClientConfig, ProxyScope},
    transport::{
        HttpRequest, HttpResponse, chain_message, decode_body, error_message, proxy_error,
        redirect_target, transport_error,
    },
};

pub(super) trait BlockingTransport: Send + Sync {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse>;
}

pub(super) struct Transport {
    client: reqwest::blocking::Client,
    base_url: url::Url,
    max_response_bytes: usize,
}

impl Transport {
    pub(super) fn new(config: &ClientConfig) -> Result<Self> {
        let mut builder = reqwest::blocking::Client::builder()
            .user_agent(concat!("playhound/", env!("CARGO_PKG_VERSION")))
            .timeout(config.request_timeout)
            .connect_timeout(config.connect_timeout)
            .danger_accept_invalid_certs(config.accept_invalid_certs)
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
            let built = match proxy.scope {
                ProxyScope::All => reqwest::Proxy::all(proxy.url.as_str()),
                ProxyScope::Http => reqwest::Proxy::http(proxy.url.as_str()),
                ProxyScope::Https => reqwest::Proxy::https(proxy.url.as_str()),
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
}

impl BlockingTransport for Transport {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse> {
        let url = self
            .base_url
            .join(&request.path)
            .map_err(|_| Error::invalid("path", "invalid request path"))?;
        let mut builder = self
            .client
            .request(request.method, url)
            .query(&request.query);
        if let Some(form) = request.form {
            builder = builder.form(&form);
        }
        let response = builder.send().map_err(transport_error)?;
        read_response(response, self.max_response_bytes)
    }
}

fn read_response(mut response: reqwest::blocking::Response, limit: usize) -> Result<HttpResponse> {
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map(std::time::Duration::from_secs);
    let location = redirect_target(response.headers());
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(Error::ResponseTooLarge { limit });
    }
    let mut bytes = Vec::new();
    response
        .by_ref()
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(body_error)?;
    if bytes.len() > limit {
        return Err(Error::ResponseTooLarge { limit });
    }
    let body = decode_body(bytes, limit)?;
    Ok(HttpResponse {
        status,
        retry_after,
        location,
        body,
    })
}

/// Reqwest wraps its own error in the one that `Read` returns.
fn body_error(error: std::io::Error) -> Error {
    error.downcast().map_or_else(
        |error| Error::Transport {
            message: chain_message(&error),
        },
        transport_error,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/blocking_transport.rs"]
mod tests;
