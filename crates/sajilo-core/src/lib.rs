//! Pure Nepali calendar, numerals and unit logic.
//!
//! This crate performs no I/O and depends on no async runtime, HTTP client or
//! Tauri type, so it compiles unchanged into the server, the desktop binary and
//! a plain `cargo test`.

pub mod backup;
pub mod calendar;
pub mod called;
pub mod config;
pub mod electricity;
pub mod error;
pub mod figures;
pub mod focus;
pub mod games;
pub mod internet;
pub mod letters;
pub mod limits;
pub mod nepal_time;
pub mod notes;
pub mod notify;
pub mod numerals;
pub mod places;
pub mod plan_move;
pub mod planner;
pub mod portfolio;
pub mod quick_plan;
pub mod rashifal;
pub mod said_day;
pub mod sharing;
pub mod sip;
pub mod sound;
pub mod tabs;
pub mod tools;
pub mod world_places;

pub use calendar::nepali_date::{NepaliDate, NepaliMonth};
pub use error::{ConversionError, Result};
pub use places::Place;
