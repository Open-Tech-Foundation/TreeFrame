//! Stopping work that is under way.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Error, ErrorCode};

/// Stops a render from another thread. Clones share one state: keep one,
/// give one to the render's options, and call [`cancel`](Self::cancel).
///
/// The render checks between nodes and pages and returns
/// `ERR_TREEFRAME_CANCELLED`. A cancelled token stays cancelled, so each
/// render that is to be stopped alone needs its own.
///
/// ```
/// use otf_treeframe_nodes::{CancelToken, ErrorCode};
///
/// let token = CancelToken::new();
/// let given = token.clone();
/// assert!(given.check().is_ok());
/// token.cancel();
/// assert_eq!(given.check().unwrap_err().code(), ErrorCode::Cancelled);
/// ```
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token nothing has cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops what has a clone of this token.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether it was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// An [`ErrorCode::Cancelled`] error once cancelled.
    pub fn check(&self) -> Result<(), Error> {
        if self.is_cancelled() {
            return Err(Error::new(ErrorCode::Cancelled, "cancelled"));
        }
        Ok(())
    }
}
