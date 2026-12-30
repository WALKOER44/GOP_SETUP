//! Shared, OS-independent building blocks for GOP.
//!
//! Defines the standard component status model (PRD §5) and the
//! error type that every future subsystem returns to the core and the UI.

pub mod error;
pub mod status;

pub use error::{GopError, GopResult};
pub use status::ComponentStatus;
