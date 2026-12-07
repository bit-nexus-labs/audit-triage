mod scan;

use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process;

#[derive(Parser)]
#[command(
    name = "audit-triage",
    version,
    about = "Triage and report Anchor lint findings"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan a path and print findings with priority and score reasons (state: milestone M3)
    Scan {
        /// Path to source code or directory to scan
        path: PathBuf,
        /// Path to state file
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// Generate a report for a scanned path
    Report {
        /// Path to source code or directory
        path: PathBuf,
        /// Path to state file
        #[arg(long)]
        state: Option<PathBuf>,
        /// Output file path
        #[arg(long)]
        out: Option<PathBuf>,
        /// Report format (md or json)
        #[arg(long)]
        format: Option<String>,
    },
    /// Mark finding status by fingerprint prefix
    Mark {
        /// Fingerprint prefix to match
        fingerprint_prefix: String,
        /// New status for the finding
        status: String,
        /// Optional note
        #[arg(long)]
        note: Option<String>,
        /// Path to state file
        #[arg(long)]
        state: Option<PathBuf>,
    },
}

fn run(cli: Cli) -> Result<i32> {
    match cli.command {
        Commands::Scan { path, state } => {
            if state.is_some() {
                bail!("--state is not implemented yet (milestone M3)");
            }
            let outcome = scan::scan(&path)?;
            print!("{}", scan::render(&outcome));
            for p in &outcome.problems {
                eprintln!("{p}");
            }
            Ok(outcome.exit_code())
        }
        Commands::Report { .. } | Commands::Mark { .. } => {
            eprintln!("not implemented yet (milestone M3-M4)");
            Ok(2)
        }
    }
}

fn main() {
    let code = match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            2
        }
    };
    process::exit(code);
}
