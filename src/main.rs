mod config;
mod scanner;
mod uploader;
mod progress;

use anyhow::Result;
use clap::{Arg, Command};
use std::path::Path;
use tracing::{error, info, Level};
use tracing_subscriber;

use config::load_config;
use scanner::MavenRepositoryScanner;
use uploader::Nexus3Uploader;
use progress::UploadProgressTracker;

#[tokio::main]
async fn main() -> Result<()> {
    let matches = Command::new("mvn_upload_rust")
        .version("0.1.0")
        .about("A Rust tool for uploading Maven artifacts to Nexus3 repositories")
        .arg(
            Arg::new("repository_path")
                .help("Path to the Maven repository or specific component")
                .required_unless_present("create-config")
                .index(1),
        )
        .arg(
            Arg::new("nexus-url")
                .long("nexus-url")
                .help("Nexus3 server URL")
                .value_name("URL"),
        )
        .arg(
            Arg::new("username")
                .long("username")
                .help("Nexus3 username")
                .value_name("USERNAME"),
        )
        .arg(
            Arg::new("password")
                .long("password")
                .help("Nexus3 password")
                .value_name("PASSWORD"),
        )
        .arg(
            Arg::new("repository-type")
                .long("repository-type")
                .help("Target repository type")
                .value_parser(["auto", "releases", "snapshots"])
                .default_value("auto"),
        )
        .arg(
            Arg::new("dry-run")
                .long("dry-run")
                .help("Dry run mode (scan only, no upload)")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            Arg::new("create-config")
                .long("create-config")
                .help("Create example configuration file")
                .action(clap::ArgAction::SetTrue),
        )
        .get_matches();

    // Handle create-config flag
    if matches.get_flag("create-config") {
        return match config::create_config_file() {
            Ok(()) => Ok(()),
            Err(e) => {
                eprintln!("Failed to create configuration file: {}", e);
                std::process::exit(1);
            }
        };
    }

    // Load configuration
    let config = match load_config() {
        Ok(config) => config,
        Err(e) => {
            eprintln!("Configuration error: {}", e);
            eprintln!("Use --create-config to create an example configuration file.");
            std::process::exit(1);
        }
    };

    // Override config with command line arguments
    let nexus_url = matches
        .get_one::<String>("nexus-url")
        .unwrap_or(&config.nexus.url)
        .clone();
    let username = matches
        .get_one::<String>("username")
        .unwrap_or(&config.nexus.username)
        .clone();
    let password = matches
        .get_one::<String>("password")
        .unwrap_or(&config.nexus.password)
        .clone();

    // Initialize logging
    let log_level = match config.logging.level.to_uppercase().as_str() {
        "DEBUG" => Level::DEBUG,
        "INFO" => Level::INFO,
        "WARN" => Level::WARN,
        "ERROR" => Level::ERROR,
        _ => Level::INFO,
    };

    tracing_subscriber::fmt()
        .with_max_level(log_level)
        .with_target(false)
        .init();

    // Get repository path
    let repository_path = matches
        .get_one::<String>("repository_path")
        .unwrap();

    // Validate path
    if !Path::new(repository_path).exists() {
        eprintln!("Error: Path does not exist: {}", repository_path);
        std::process::exit(1);
    }

    // Create scanner
    let scanner = match MavenRepositoryScanner::new(repository_path) {
        Ok(scanner) => scanner,
        Err(e) => {
            eprintln!("Error creating scanner: {}", e);
            std::process::exit(1);
        }
    };

    // Scan repository
    info!("Scanning Maven repository: {}", repository_path);
    let components = match scanner.scan_repository() {
        Ok(components) => components,
        Err(e) => {
            eprintln!("Error scanning repository: {}", e);
            std::process::exit(1);
        }
    };

    // Print scan summary
    scanner.print_scan_summary(&components);

    if components.is_empty() {
        info!("No Maven components found. Exiting.");
        return Ok(());
    }

    // Handle dry run
    if matches.get_flag("dry-run") {
        println!("Dry run mode: scanning only, no uploads performed.");
        return Ok(());
    }

    // Get repository type
    let repository_type = matches
        .get_one::<String>("repository-type")
        .unwrap();

    // Create uploader
    info!("Initializing Nexus3 uploader...");
    let uploader = match Nexus3Uploader::new(
        nexus_url,
        username,
        password,
        config.upload,
    ) {
        Ok(uploader) => uploader,
        Err(e) => {
            eprintln!("Error creating uploader: {}", e);
            std::process::exit(1);
        }
    };

    // Test connection
    info!("Testing connection to Nexus3 server...");
    if !uploader.test_connection().await {
        eprintln!("Failed to connect to Nexus3 server. Please check your configuration.");
        std::process::exit(1);
    }

    // Initialize progress tracker
    let mut progress_tracker = UploadProgressTracker::new();
    progress_tracker.start_upload(components.len());

    // Upload components
    info!("Starting upload of {} components...", components.len());

    for component in &components {
        // Determine target repository
        let target_repo = determine_target_repository(&component.version, repository_type);

        if let Some(repo) = target_repo {
            let result = uploader.upload_component(
                &component.files,
                &component.group_id,
                &component.artifact_id,
                &component.version,
                &repo,
            ).await;

            progress_tracker.add_result(result);

            // If upload failed and should_stop is true, break
            if let Some(last_result) = progress_tracker.failed_results.last() {
                if last_result.should_stop {
                    error!("Stopping upload process due to repeated failures.");
                    break;
                }
            }
        } else {
            // Cannot determine target repository
            let result = uploader::UploadResult {
                success: false,
                message: format!("Cannot determine target repository for version: {}", component.version),
                component_id: format!("{}:{}:{}", component.group_id, component.artifact_id, component.version),
                repository: "unknown".to_string(),
                skipped: false,
                warning: false,
                should_stop: false,
            };
            progress_tracker.add_result(result);
        }
    }

    // Finish upload and show summary
    let summary = progress_tracker.finish_upload();

    // Exit with appropriate code
    if summary.failed_uploads == 0 {
        println!("✅ All components uploaded successfully!");
        Ok(())
    } else {
        eprintln!("❌ Some components failed to upload.");
        std::process::exit(1);
    }
}

fn determine_target_repository(version: &str, repository_type: &str) -> Option<String> {
    match repository_type {
        "releases" => Some("maven-releases".to_string()),
        "snapshots" => Some("maven-snapshots".to_string()),
        "auto" => {
            let version_lower = version.to_lowercase();
            if version_lower.contains("snapshot") ||
               version_lower.contains("alpha") ||
               version_lower.contains("beta") ||
               version_lower.contains("rc") {
                Some("maven-snapshots".to_string())
            } else {
                Some("maven-releases".to_string())
            }
        }
        _ => None,
    }
}
