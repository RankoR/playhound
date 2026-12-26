//! Results of single checks.

use playhound::{Error, ErrorKind};

/// A difference between Google Play and what the library expects.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Break {
    /// Stable name of check and problem, for example `apps.data_safety`.
    pub key: String,
    /// What the check wanted.
    pub expected: String,
    /// What it got.
    pub found: String,
}

impl Break {
    /// Creates a break. The key gets only characters that a key may have.
    pub fn new(
        check: &str,
        problem: &str,
        expected: impl Into<String>,
        found: impl Into<String>,
    ) -> Self {
        Self {
            key: format!("{}.{}", key_part(check), key_part(problem)),
            expected: expected.into(),
            found: found.into(),
        }
    }
}

/// Turns a name or a sentence into a part of a key.
#[must_use]
pub fn key_part(text: &str) -> String {
    text.chars()
        .map(|c| match c.to_ascii_lowercase() {
            c @ ('a'..='z' | '0'..='9' | '_' | '.' | '-') => c,
            _ => '-',
        })
        .collect()
}

/// Why a check gave no result. None of these says that the library is broken.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Obstacle {
    /// Google asked the client to slow down.
    RateLimited,
    /// Google asked the client to solve a captcha.
    Blocked,
    /// No answer came from Google.
    Unreachable,
    /// Google had an error of its own or refused the client.
    Refused(u16),
    /// The check needs data of another check, which did not get it.
    Needs(&'static str),
    /// The check took too long.
    TooSlow,
    /// The program has no time left for the check.
    NoTime,
}

/// Reports whether an HTTP status is an answer to the client and not to the call:
/// a call that is gone gives 404 or an RPC status.
#[must_use]
pub fn is_refusal(status: u16) -> bool {
    status == 403 || status >= 500
}

impl Obstacle {
    /// Returns the obstacle behind an error, or `None` when the error is a break.
    #[must_use]
    pub fn behind(error: &Error) -> Option<Self> {
        match error {
            Error::RateLimited { .. } => Some(Self::RateLimited),
            Error::Blocked => Some(Self::Blocked),
            Error::Transport { .. } => Some(Self::Unreachable),
            Error::HttpStatus { status } if is_refusal(*status) => Some(Self::Refused(*status)),
            _ => None,
        }
    }
}

impl std::fmt::Display for Obstacle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RateLimited => f.write_str("rate limit"),
            Self::Blocked => f.write_str("captcha"),
            Self::Unreachable => f.write_str("connection failure"),
            Self::Refused(status) => write!(f, "HTTP status {status}"),
            Self::Needs(check) => write!(f, "not run, needs the data of `{check}`"),
            Self::TooSlow => f.write_str("took too long"),
            Self::NoTime => f.write_str("no time left"),
        }
    }
}

/// Describes an error without anything that can name an application, a person,
/// or an address.
#[must_use]
pub fn describe(error: &Error) -> String {
    match error {
        Error::RpcStatus { .. }
        | Error::HttpStatus { .. }
        | Error::UnexpectedResponse { .. }
        | Error::Parse { .. }
        | Error::ResponseTooLarge { .. } => format!("{:?}: {error}", error.kind()),
        _ => kind_name(error.kind()),
    }
}

fn kind_name(kind: ErrorKind) -> String {
    format!("{kind:?}")
}

/// Result of one check in one round.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CheckResult {
    /// What is broken.
    pub breaks: Vec<Break>,
    /// Why the check did not finish.
    pub obstacle: Option<Obstacle>,
}

impl CheckResult {
    /// Reports whether the check finished without a break.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.breaks.is_empty() && self.obstacle.is_none()
    }
}
