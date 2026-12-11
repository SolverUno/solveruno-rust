//! Solve Imperva (Incapsula) with the solver.uno Rust SDK.
//!
//! Run: SOLVER_UNO_KEY=uno_test_... cargo run --example imperva
use solveruno::{tasks::Imperva, Client, SolveOptions};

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

    let request = Imperva::new(
        "https://example.com/login",
        "https://example.com/_Incapsula_Resource?SWJIYLWA=XXXXXXXXXXXXXXXX",
        "visid_incap_XXXXXXX=XXXXXXXX; incap_ses_XXX_XXXXXXX=XXXXXXXX",
        "http://user:pass@203.0.113.10:8080",
    );

    let task = client.solve(&request, SolveOptions::default()).await?;
    println!("task {} is {}", task.id, task.status);
    if let Some(solution) = &task.solution {
        println!("{}", serde_json::to_string_pretty(solution)?);
    }
    Ok(())
}
