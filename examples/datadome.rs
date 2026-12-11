//! Solve DataDome with the solver.uno Rust SDK.
//!
//! Run: SOLVER_UNO_KEY=uno_test_... cargo run --example datadome
use solveruno::{tasks::Datadome, Client, SolveOptions};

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

    let request = Datadome::new(
        "https://example.com/login",
        "https://geo.captcha-delivery.com/captcha/?initialCid=xxxxxxxx",
        "http://user:pass@203.0.113.10:8080",
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36",
    );

    let task = client.solve(&request, SolveOptions::default()).await?;
    println!("task {} is {}", task.id, task.status);
    if let Some(solution) = &task.solution {
        println!("{}", serde_json::to_string_pretty(solution)?);
    }
    Ok(())
}
