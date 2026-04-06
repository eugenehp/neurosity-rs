//! Error types for the Neurosity Cloud API wrapper.

/// All errors that can occur within the Neurosity client library.
#[derive(Debug, thiserror::Error)]
pub enum NeurosityError {
    /// A feature is not supported on this platform.
    #[error("Not supported: {0}")]
    NotSupported(String),

    /// Firebase authentication failed (bad credentials or network error).
    #[error("Authentication failed: {0}")]
    AuthFailed(String),

    /// A Neurosity API operation returned an error.
    #[error("API error: {0}")]
    ApiError(String),

    /// An API call was attempted before `login()` was called.
    #[error("Not authenticated")]
    NotAuthenticated,

    /// The specified device ID was not found.
    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    /// An HTTP transport error occurred.
    #[error("HTTP error: {0}")]
    Http(String),

    /// A JSON serialisation or deserialisation error occurred.
    #[error("JSON error: {0}")]
    Json(String),
}
