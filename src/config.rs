use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NexusConfig {
    pub url: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadConfig {
    pub max_retries: u32,
    pub retry_delay: u64,
    pub timeout: u64,
    pub chunk_size: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub nexus: NexusConfig,
    pub upload: UploadConfig,
    pub logging: LoggingConfig,
}

impl Default for NexusConfig {
    fn default() -> Self {
        Self {
            url: "http://127.0.0.1:58081/nexus".to_string(),
            username: "admin".to_string(),
            password: "admin123".to_string(),
        }
    }
}

impl Default for UploadConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            retry_delay: 3,
            timeout: 30,
            chunk_size: 8192,
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "INFO".to_string(),
            file_path: None,
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            nexus: NexusConfig::default(),
            upload: UploadConfig::default(),
            logging: LoggingConfig::default(),
        }
    }
}

pub fn load_config() -> Result<AppConfig> {
    // Try to load from environment variables first
    if let Ok(config) = load_from_env() {
        tracing::info!("Configuration loaded from environment variables");
        return Ok(config);
    }

    // Try to load from config file
    if let Ok(config_path) = get_config_path() {
        if config_path.exists() {
            tracing::info!("Configuration loaded from config file: {:?}", config_path);
            return load_from_file(&config_path);
        }
    }

    // No configuration found - show example and exit
    show_config_example();
    Err(anyhow!("No configuration found. Please create a configuration file."))
}

fn load_from_env() -> Result<AppConfig> {
    let nexus_url = env::var("NEXUS_URL")
        .map_err(|_| anyhow!("NEXUS_URL environment variable not set"))?;
    let nexus_username = env::var("NEXUS_USERNAME")
        .map_err(|_| anyhow!("NEXUS_USERNAME environment variable not set"))?;
    let nexus_password = env::var("NEXUS_PASSWORD")
        .map_err(|_| anyhow!("NEXUS_PASSWORD environment variable not set"))?;

    Ok(AppConfig {
        nexus: NexusConfig {
            url: nexus_url,
            username: nexus_username,
            password: nexus_password,
        },
        upload: UploadConfig {
            max_retries: env::var("UPLOAD_MAX_RETRIES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| UploadConfig::default().max_retries),
            retry_delay: env::var("UPLOAD_RETRY_DELAY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| UploadConfig::default().retry_delay),
            timeout: env::var("UPLOAD_TIMEOUT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| UploadConfig::default().timeout),
            chunk_size: env::var("UPLOAD_CHUNK_SIZE")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| UploadConfig::default().chunk_size),
        },
        logging: LoggingConfig {
            level: env::var("LOG_LEVEL")
                .ok()
                .unwrap_or_else(|| LoggingConfig::default().level),
            file_path: env::var("LOG_FILE_PATH").ok(),
        },
    })
}

fn load_from_file(path: &PathBuf) -> Result<AppConfig> {
    let content = fs::read_to_string(path)?;
    let config: AppConfig = toml::from_str(&content)?;
    Ok(config)
}

fn get_config_path() -> Result<PathBuf> {
    let home_dir = dirs::home_dir()
        .ok_or_else(|| anyhow!("Could not find home directory"))?;
    let config_dir = home_dir.join(".mvn_upload");
    Ok(config_dir.join("config.toml"))
}

fn show_config_example() {
    let example_config = AppConfig::default();
    let toml_str = toml::to_string_pretty(&example_config).unwrap();

    eprintln!("No configuration found!");
    eprintln!("Please create a configuration file at ~/.mvn_upload/config.toml");
    eprintln!("\nExample configuration:");
    eprintln!("```toml");
    eprintln!("{}", toml_str);
    eprintln!("```");
    eprintln!("\nAlternatively, you can set environment variables:");
    eprintln!("  NEXUS_URL=http://127.0.0.1:58081/nexus");
    eprintln!("  NEXUS_USERNAME=admin");
    eprintln!("  NEXUS_PASSWORD=your_password");
    eprintln!("  LOG_LEVEL=INFO  # Optional");
}

pub fn create_config_file() -> Result<()> {
    let config_path = get_config_path()?;

    // Create directory if it doesn't exist
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let example_config = AppConfig::default();
    let toml_str = toml::to_string_pretty(&example_config)?;

    fs::write(&config_path, toml_str)?;
    println!("Configuration file created at: {:?}", config_path);
    println!("Please edit the file with your Nexus3 connection details.");

    Ok(())
}