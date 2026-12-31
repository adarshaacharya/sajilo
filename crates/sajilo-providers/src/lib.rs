//! Upstream fetchers and parsers for every public source Sajilo reads.
//!
//! Fetching and parsing are deliberately separate: each provider exposes a
//! `parse` that takes the raw bytes it was given, so every parser test runs
//! against a recorded fixture and no test in this crate touches the network.
//! Live checks live in `.github/workflows/smoke.yml` and run on a schedule.

pub mod annapurna_dates;
pub mod boid;
pub mod cdsc;
pub mod crypto;
pub mod dividends;
pub mod download;
pub mod error;
pub mod fenegosida;
pub mod fund_nav_history;
pub mod government_updates;
pub mod hamropatro;
pub mod hamropatro_metals;
pub mod html;
pub mod http;
pub mod jobs;
pub mod kalimati;
pub mod kantipur;
pub mod market_status;
pub mod merolagani;
pub mod mutual_funds;
pub mod nea;
pub mod nepalipatro;
pub mod nepse_intraday;
pub mod noc;
pub mod nrb;
pub mod open_meteo;
pub mod ratopati;
pub mod ratopati_rashifal;
pub mod rss;
pub mod sharehub_chart;
pub mod sharehub_live;
pub mod sharesansar;
pub mod worldlink;

pub use error::{ProviderError, Result};
pub use http::HttpClient;
