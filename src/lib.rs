//! Rust client for the [solver.uno](https://solver.uno) captcha solving API.
//!
//! One request solves one captcha: [`Client::solve`] keeps the connection open until the task
//! is finished (up to 120 seconds), so there is no polling.
//!
//! ```no_run
//! use solveruno::{tasks::Turnstile, Client, SolveOptions};
//!
//! # async fn run() -> Result<(), solveruno::Error> {
//! let client = Client::new()?; // reads SOLVER_UNO_KEY
//! let task = client
//!     .solve(
//!         &Turnstile::new("https://example.com/login", "0x4AAAAAAAXXXXXXXXXXXXXX"),
//!         SolveOptions::default(),
//!     )
//!     .await?;
//! println!("{:?}", task.solution.as_ref().and_then(|s| s.token()));
//! # Ok(())
//! # }
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]
// The error enum carries the full API error by value, as the SDK contract specifies.
#![allow(clippy::result_large_err)]

mod client;
mod error;
pub mod tasks;
mod types;

pub use client::{Client, ClientBuilder, SolveOptions, Verdict, DEFAULT_BASE_URL};
pub use error::{codes, ApiError, Error, ErrorKind, TaskFailed};
pub use tasks::{RawTask, TaskRequest, TASK_TYPES};
pub use types::{
    Balance, ErrorDetail, FieldError, Plan, PublicPlans, Solution, Task, Usage, UsageRow,
};

/// Version of this crate.
pub const VERSION: &str = "0.1.0";
