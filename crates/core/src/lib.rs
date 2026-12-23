//! The part a Nintendo DS talks to: DNS, Nintendo's login server and the Mystery Gift download server.
pub mod cert;
pub mod contents;
pub mod dns;
pub mod form;
pub mod game;
pub mod gift;
pub mod library;
pub mod mon;
pub mod pokebox;
pub mod presence;
pub mod trade;
pub mod server;
pub mod ssl3;
pub mod wfc;

pub use contents::Contents;
pub use game::{Game, GameCode, Generation};
pub use gift::{Gift, GiftKind};
pub use mon::Mon;
pub use library::{Library, Shelved};
pub use server::{Config, Server};
pub use wfc::{GiftShelf, PostOffice, Step, StepKind};
