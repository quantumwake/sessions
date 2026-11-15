//! The core: what a session is, how it is summarized and searched. No I/O.

pub mod agent;
pub mod search;
pub mod session;
pub mod text;
pub mod transcript;

pub use agent::{Agent, SessionKey};
pub use search::{Hit, Query};
pub use session::{corpus, digest, Session};
pub use transcript::{Message, Role, ToolCall, Transcript};
