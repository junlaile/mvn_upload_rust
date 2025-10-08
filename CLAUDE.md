# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

`mvn_upload_rust` is a Rust command-line tool for uploading Maven artifacts to Nexus3 repositories. The tool scans Maven repository structures and uploads components (JARs, POMs, etc.) to a Nexus3 server with proper authentication and retry mechanisms.

## Common Development Commands

### Building
```bash
cargo build
cargo build --release
```

### Running
```bash
# Basic usage
cargo run -- <repository_path>

# With custom Nexus3 settings
cargo run -- <repository_path> --nexus-url http://localhost:8081/nexus --username admin --password admin123

# Dry run (scan only)
cargo run -- <repository_path> --dry-run

# Create configuration file
cargo run -- --create-config
```

### Testing
```bash
cargo test
```

### Linting and Formatting
```bash
cargo clippy
cargo fmt
```

## Code Architecture

The project is structured into several key modules:

### Core Modules

1. **main.rs** - Entry point and command-line interface using `clap`
   - Handles CLI arguments and configuration loading
   - Orchestrates the scanning and upload process
   - Manages error handling and exit codes

2. **scanner.rs** - Maven repository scanning logic
   - `MavenRepositoryScanner` identifies Maven components in directory structures
   - Detects version directories, artifact directories, and group directories
   - Extracts Maven coordinates (groupId, artifactId, version) from file paths
   - Collects all relevant files (.jar, .pom, .war, .ear, etc.)

3. **uploader.rs** - Nexus3 upload functionality
   - `Nexus3Uploader` handles HTTP communication with Nexus3 REST API
   - Implements retry logic and error handling
   - Supports both releases and snapshots repositories
   - Checks for existing components to avoid duplicates

4. **config.rs** - Configuration management
   - Supports both TOML configuration files and environment variables
   - Default config location: `~/.mvn_upload/config.toml`
   - Environment variables: `NEXUS_URL`, `NEXUS_USERNAME`, `NEXUS_PASSWORD`

5. **progress.rs** - Progress tracking and reporting
   - `UploadProgressTracker` provides visual progress bars
   - Tracks successful, failed, and skipped uploads
   - Generates detailed upload summaries

### Key Dependencies

- `tokio` - Async runtime for HTTP operations
- `reqwest` - HTTP client with multipart form support
- `serde` - Serialization/deserialization for configuration
- `clap` - Command-line argument parsing
- `anyhow` - Error handling
- `tracing` - Structured logging
- `indicatif` - Progress bars
- `walkdir` - Directory traversal

### Configuration

The tool supports multiple configuration methods:

1. **Configuration file** (TOML format):
   ```toml
   [nexus]
   url = "http://127.0.0.1:58081/nexus"
   username = "admin"
   password = "admin123"

   [upload]
   max_retries = 3
   retry_delay = 3
   timeout = 30
   chunk_size = 8192

   [logging]
   level = "INFO"
   ```

2. **Environment variables**:
   - `NEXUS_URL`, `NEXUS_USERNAME`, `NEXUS_PASSWORD`
   - `UPLOAD_MAX_RETRIES`, `UPLOAD_RETRY_DELAY`, `UPLOAD_TIMEOUT`
   - `LOG_LEVEL`

### Maven Repository Detection

The scanner intelligently identifies Maven repository structures:
- **Version directories**: Contain actual Maven artifacts (.jar, .pom files)
- **Artifact directories**: Contain version subdirectories
- **Group directories**: Contain artifact subdirectories following Maven group conventions

### Upload Process

1. Scan repository to identify all Maven components
2. Test connection to Nexus3 server
3. For each component:
   - Determine target repository (releases vs snapshots based on version)
   - Check if component already exists (for releases repository)
   - Upload all files with proper Maven metadata
   - Handle retries and failures
4. Provide detailed progress reporting and summary