//! Error type for the crate.

/// Result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong talking to COROS.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Network or TLS failure, or a timeout.
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    /// The server answered with a non-2xx status.
    #[error("unexpected status {status}: {body}")]
    Status {
        /// HTTP status code.
        status: u16,
        /// Start of the body (at most 2 KB).
        body: String,
    },
    /// COROS reported a failure in its `result` field.
    #[error("coros error {code}: {message}")]
    Api {
        /// The `result` code, unchanged.
        code: String,
        /// COROS's `message`, followed by the endpoint path in parentheses when COROS reported the
        /// failure. The text is for people: match on `code`, not on this.
        message: String,
    },
    /// Result 1019: the token is invalid. Also returned when the region is wrong.
    #[error("token invalid (1019); it may have expired or the region may be wrong")]
    TokenInvalid,
    /// Result 1030: account or password does not match.
    #[error("bad credentials (1030)")]
    BadCredentials,
    /// The account has two-factor login on; a code is needed to finish.
    #[error("two-factor login required")]
    TwoFactorRequired,
    /// The reply was not the expected shape.
    #[error("could not decode reply from {path}: {source}")]
    Decode {
        /// Endpoint path.
        path: String,
        /// Underlying error.
        source: serde_json::Error,
    },
    /// A caller argument was rejected before any request was made.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The server kept sending pages past the safety cap.
    #[error("stopped after too many pages")]
    PageLimit,
    /// A reply was larger than the safety cap.
    #[error("reply larger than {limit} bytes")]
    TooLarge {
        /// The cap that was exceeded, in bytes.
        limit: usize,
    },
    /// File system error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
