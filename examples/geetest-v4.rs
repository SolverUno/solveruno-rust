//! Solve GeeTest v4 with the solver.uno Rust SDK.
//!
//! Run: SOLVER_UNO_KEY=uno_test_... cargo run --example geetest-v4
use solveruno::{tasks::GeetestV4, Client, SolveOptions};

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

    let request = GeetestV4::new(
        "https://example.com/login",
        "e392e1d7fd421dc63325744d5a2b9c73",
    );

    let task = client.solve(&request, SolveOptions::default()).await?;
    println!("task {} is {}", task.id, task.status);
    if let Some(solution) = &task.solution {
        println!("{}", serde_json::to_string_pretty(solution)?);
    }
    Ok(())
}
