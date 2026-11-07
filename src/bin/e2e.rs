use anyhow::{Result, bail};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    sim_telemetry_server::e2e::load_environment()?;

    let command = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "help".to_string());
    match command.as_str() {
        "check-safety" => {
            let database = sim_telemetry_server::e2e::validate_configuration(true)?;
            println!("E2E safety checks passed for database {database}");
        }
        "db-start" => sim_telemetry_server::e2e::database_start()?,
        "db-reset" => sim_telemetry_server::e2e::database_reset().await?,
        "db-migrate" => sim_telemetry_server::e2e::database_migrate().await?,
        "db-seed" => sim_telemetry_server::e2e::database_seed().await?,
        "prepare" => sim_telemetry_server::e2e::prepare().await?,
        "health" => sim_telemetry_server::e2e::wait_for_health().await?,
        "smoke" => sim_telemetry_server::e2e::smoke_verify().await?,
        "cleanup" => sim_telemetry_server::e2e::cleanup()?,
        "server" => {
            sim_telemetry_server::e2e::validate_configuration(false)?;
            tracing_subscriber::fmt()
                .with_env_filter(EnvFilter::from_default_env())
                .try_init()
                .ok();
            sim_telemetry_server::server::run().await?;
        }
        "help" | "--help" | "-h" => print_help(),
        unknown => {
            print_help();
            bail!("Unknown E2E command: {unknown}");
        }
    }

    Ok(())
}

fn print_help() {
    eprintln!(
        "Commands: check-safety, db-start, db-reset, db-migrate, db-seed, prepare, server, health, smoke, cleanup"
    );
}
