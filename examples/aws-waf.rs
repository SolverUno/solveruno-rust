//! Solve AWS WAF with the solver.uno Rust SDK.
//!
//! Run: SOLVER_UNO_KEY=uno_test_... cargo run --example aws-waf
use solveruno::{tasks::AwsWaf, Client, SolveOptions};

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

    let request = AwsWaf::new(
        "https://example.com/login",
        "AQIDAHjcYuXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX",
        "CgAFRjIwXXXXXXXX",
        "zPT0jOl1XXXXXXXXXXXXXXXXXXXXXXXX",
    );

    let task = client.solve(&request, SolveOptions::default()).await?;
    println!("task {} is {}", task.id, task.status);
    if let Some(solution) = &task.solution {
        println!("{}", serde_json::to_string_pretty(solution)?);
    }
    Ok(())
}
