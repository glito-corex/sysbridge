use std::fmt;

/// Error returned by `system_lib` operations.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A call to the operating system failed.
    Os {
        /// Name of the failing operation.
        operation: &'static str,
        /// Native error code.
        code: u32,
    },
    /// An application loop is already running on this thread.
    AlreadyRunning,
    /// The operation needs a running application.
    NotRunning,
}

/// Result alias used by this crate.
pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Os { operation, code } => write!(f, "{operation} failed (OS error {code})"),
            Error::AlreadyRunning => f.write_str("an application loop is already running"),
            Error::NotRunning => f.write_str("the application is not running"),
        }
    }
}

impl std::error::Error for Error {}
