use std::time::Duration;

/// The broad category of a [`Error`], useful for CLI exit-code mapping.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// Caller-provided input was invalid.
    InvalidInput,
    /// The requested application does not exist, was removed, or is blocked in
    /// the requested country, or the requested review does not exist.
    NotFound,
    /// Google Play asked the caller to slow down.
    RateLimited,
    /// Google blocked the caller and asks for a captcha.
    Blocked,
    /// An HTTP request failed with a non-success status.
    HttpStatus,
    /// Google Play answered over HTTP but rejected the storefront call.
    RpcStatus,
    /// A connection, DNS, TLS, or timeout error occurred.
    Transport,
    /// The response exceeded the configured size bound.
    ResponseTooLarge,
    /// Google returned a response shape that is not recognized.
    UnexpectedResponse,
    /// A recognized response contained invalid data.
    Parse,
    /// Client construction failed.
    Configuration,
}

/// Errors returned by PlayHound.
#[derive(Clone, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Invalid caller input.
    #[error("invalid {field}: {message}")]
    InvalidInput {
        /// The invalid field.
        field: &'static str,
        /// A redacted explanation.
        message: String,
    },

    /// Application not found.
    ///
    /// Google Play gives the same answer for an ID that never existed, for a
    /// removed application, and for one that is blocked in the requested
    /// country. Try another country before treating the application as gone.
    /// An application that is merely not offered in a country usually still has
    /// a listing there, with [`available`](crate::AppDetails::available) false.
    #[error("application not found: {app_id}")]
    AppNotFound {
        /// Requested application ID.
        app_id: String,
    },

    /// Review not found.
    ///
    /// Google Play has no such review for the requested application. It may have
    /// been removed, or it may belong to another application.
    #[error("review not found: {review_id}")]
    ReviewNotFound {
        /// Requested review ID.
        review_id: String,
    },

    /// Request rate-limited by the upstream service.
    #[error("request rate limited")]
    RateLimited {
        /// Server-provided delay, when present.
        retry_after: Option<Duration>,
    },

    /// Google redirected the request to its captcha page.
    ///
    /// Only a person can solve the captcha. Unlike after
    /// [`RateLimited`](Self::RateLimited), another request after a short pause is
    /// unlikely to help and may prolong the block, so the retry policy does not
    /// cover this error.
    #[error("blocked by Google, which asks for a captcha")]
    Blocked,

    /// An unexpected HTTP status.
    #[error("HTTP request failed with status {status}")]
    HttpStatus {
        /// Numeric HTTP status.
        status: u16,
    },

    /// The storefront rejected a call that arrived with HTTP status 200.
    ///
    /// The code follows the canonical gRPC numbering, but Google does not use it
    /// strictly: 5 (not found) is also the answer to an invalid page token or
    /// another invalid argument. The code alone does not prove that an
    /// application is missing.
    #[error("{operation} request rejected with RPC status {code}{}", rpc_status_name(*code))]
    RpcStatus {
        /// Operation being requested.
        operation: &'static str,
        /// Canonical status code.
        code: u32,
    },

    /// Network or TLS failure.
    #[error("transport error: {message}")]
    Transport {
        /// The failure and its reason, such as a DNS, TLS, or proxy error. It
        /// holds neither the requested URL nor credentials.
        message: String,
    },

    /// Response body larger than configured.
    #[error("response body exceeded configured limit of {limit} bytes")]
    ResponseTooLarge {
        /// Configured byte limit.
        limit: usize,
    },

    /// Upstream response no longer has a recognized shape.
    #[error("unexpected {operation} response: {message}")]
    UnexpectedResponse {
        /// Operation being parsed.
        operation: &'static str,
        /// A non-sensitive explanation.
        message: String,
    },

    /// Recognized data could not be converted.
    #[error("failed to parse {operation} response: {message}")]
    Parse {
        /// Operation being parsed.
        operation: &'static str,
        /// A non-sensitive explanation.
        message: String,
    },

    /// Invalid client configuration.
    #[error("client configuration error: {message}")]
    Configuration {
        /// A redacted explanation.
        message: String,
    },
}

impl Error {
    /// Returns the stable broad error category.
    pub const fn kind(&self) -> ErrorKind {
        match self {
            Self::InvalidInput { .. } => ErrorKind::InvalidInput,
            Self::AppNotFound { .. } | Self::ReviewNotFound { .. } => ErrorKind::NotFound,
            Self::RateLimited { .. } => ErrorKind::RateLimited,
            Self::Blocked => ErrorKind::Blocked,
            Self::HttpStatus { .. } => ErrorKind::HttpStatus,
            Self::RpcStatus { .. } => ErrorKind::RpcStatus,
            Self::Transport { .. } => ErrorKind::Transport,
            Self::ResponseTooLarge { .. } => ErrorKind::ResponseTooLarge,
            Self::UnexpectedResponse { .. } => ErrorKind::UnexpectedResponse,
            Self::Parse { .. } => ErrorKind::Parse,
            Self::Configuration { .. } => ErrorKind::Configuration,
        }
    }

    pub(crate) fn invalid(field: &'static str, message: impl Into<String>) -> Self {
        Self::InvalidInput {
            field,
            message: message.into(),
        }
    }

    pub(crate) fn unexpected(operation: &'static str, message: impl Into<String>) -> Self {
        Self::UnexpectedResponse {
            operation,
            message: message.into(),
        }
    }
}

const fn rpc_status_name(code: u32) -> &'static str {
    match code {
        3 => " (invalid argument)",
        5 => " (not found)",
        7 => " (permission denied)",
        13 => " (internal)",
        16 => " (unauthenticated)",
        _ => "",
    }
}

/// PlayHound result type.
pub type Result<T> = std::result::Result<T, Error>;
