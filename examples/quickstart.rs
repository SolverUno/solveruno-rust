//! Sandbox quick start: solve a Turnstile captcha and print the token.
//!
//! Run: SOLVER_UNO_KEY=uno_test_... cargo run --example quickstart
use solveruno::{tasks::Turnstile, Client, SolveOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("SOLVER_UNO_KEY")
        .unwrap_or_default()
        .trim()
        .is_empty()
    {
        eprintln!(
            "Set SOLVER_UNO_KEY to your solver.uno API key (a free uno_test_ sandbox key works)."
        );
        std::process::exit(2);
    }
    let client = Client::new()?;
    let request = Turnstile::new("https://example.com/login", "0x4AAAAAAAXXXXXXXXXXXXXX");
    let task = client.solve(&request, SolveOptions::default()).await?;
    let token = task
        .solution
        .as_ref()
        .and_then(|s| s.token())
        .unwrap_or_default();
    println!("{token}");
    Ok(())
}
