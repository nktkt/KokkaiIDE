//! Hybrid AI Policy/Diet RAG Assistant, Persistent Chat Sessions & Draft Consistency Checker.

pub mod assistant;
pub mod crypto;
pub mod draft_checker;
pub mod http_client;
pub mod persistence;

pub use assistant::{AiService, AiStreamEvent};
pub use draft_checker::check_draft;
pub use persistence::{
    create_session, delete_session, get_session_with_messages, list_sessions, update_session,
};
