use anyhow::{anyhow, Result};
use reqwest::multipart::{Form, Part};
use reqwest::{Client, StatusCode};
use std::time::Duration;
use tokio::time::sleep;
use tracing::{debug, error, info, warn};
use crate::config::UploadConfig;

#[derive(Debug, Clone)]
pub struct UploadResult {
    pub success: bool,
    pub message: String,
    pub component_id: String,
    pub repository: String,
    pub skipped: bool,
    pub warning: bool,
    pub should_stop: bool,
}


pub struct Nexus3Uploader {
    client: Client,
    base_url: String,
    username: String,
    password: String,
    config: UploadConfig,
}

impl Nexus3Uploader {
    pub fn new(
        base_url: String,
        username: String,
        password: String,
        config: UploadConfig,
    ) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout))
            .build()?;

        // Remove trailing slash from base URL if present
        let base_url = base_url.trim_end_matches('/').to_string();

        Ok(Self {
            client,
            base_url,
            username,
            password,
            config,
        })
    }

    pub async fn test_connection(&self) -> bool {
        let url = format!("{}/service/metrics/ping", self.base_url);

        match self.client
            .get(&url)
            .basic_auth(&self.username, Some(&self.password))
            .send()
            .await
        {
            Ok(response) => {
                if response.status().is_success() {
                    info!("Successfully connected to Nexus3 server");
                    true
                } else {
                    error!("Failed to connect to Nexus3: {}", response.status());
                    false
                }
            }
            Err(e) => {
                error!("Failed to connect to Nexus3: {}", e);
                false
            }
        }
    }

    pub async fn upload_component(
        &self,
        files: &[std::path::PathBuf],
        group_id: &str,
        artifact_id: &str,
        version: &str,
        repository: &str,
    ) -> UploadResult {
        let component_id = format!("{}:{}:{}", group_id, artifact_id, version);

        // Skip snapshot repository uploads as Nexus3 doesn't support REST API uploads to snapshots
        if repository.contains("snapshots") {
            warn!("Skipping component {} - Nexus3 does not support REST API uploads to snapshot repositories", component_id);
            return UploadResult {
                success: true,
                message: "Skipped - snapshot uploads not supported via REST API".to_string(),
                component_id,
                repository: repository.to_string(),
                skipped: true,
                warning: true,
                should_stop: false,
            };
        }

        // Check if component already exists (only for releases repository)
        if repository.contains("releases") {
            if let Ok(exists) = self.check_component_exists(
                group_id, artifact_id, version, repository
            ).await {
                if exists {
                    info!("Component {} already exists in repository {}, skipping", component_id, repository);
                    return UploadResult {
                        success: true,
                        message: "Component already exists".to_string(),
                        component_id,
                        repository: repository.to_string(),
                        skipped: true,
                        warning: false,
                        should_stop: false,
                    };
                }
            }
        }

        // Upload all files in a single request
        let result = self.upload_all_files_as_component(
            files,
            group_id,
            artifact_id,
            version,
            repository,
        ).await;

        result
    }

    async fn upload_all_files_as_component(
        &self,
        files: &[std::path::PathBuf],
        group_id: &str,
        artifact_id: &str,
        version: &str,
        repository: &str,
    ) -> UploadResult {
        let component_id = format!("{}:{}:{}", group_id, artifact_id, version);

        // Prepare the upload URL
        let url = format!(
            "{}/service/rest/v1/components?repository={}",
            self.base_url, repository
        );

        self.upload_all_files_with_retry(
            &url,
            files,
            group_id,
            artifact_id,
            version,
            &component_id,
            repository,
        ).await
    }

    async fn create_multi_asset_multipart_form(
        &self,
        files: &[std::path::PathBuf],
        group_id: &str,
        artifact_id: &str,
        version: &str,
    ) -> Result<Form> {
        let mut form = Form::new()
            .part("maven2.groupId", Part::text(group_id.to_string()))
            .part("maven2.artifactId", Part::text(artifact_id.to_string()))
            .part("maven2.version", Part::text(version.to_string()))
            .part("maven2.generate-pom", Part::text("false"));

        // Add each file as a separate asset
        for (index, file_path) in files.iter().enumerate() {
            let file_content = tokio::fs::read(file_path).await
                .map_err(|e| anyhow!("Failed to read file {}: {}", file_path.display(), e))?;

            let file_name = file_path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown");

            // Extract file extension
            let extension = if let Some(dot_pos) = file_name.rfind('.') {
                file_name[dot_pos + 1..].to_string()
            } else {
                "".to_string()
            };

            // Extract classifier if present
            let classifier = if file_name.contains(&format!("{}-{}-", artifact_id, version)) {
                // Extract classifier between version and extension
                let prefix = format!("{}-{}-", artifact_id, version);
                let suffix_start = file_name.find(&prefix).unwrap_or(0) + prefix.len();
                let suffix_end = file_name.rfind('.').unwrap_or(file_name.len());

                if suffix_start < suffix_end {
                    Some(file_name[suffix_start..suffix_end].to_string())
                } else {
                    None
                }
            } else {
                None
            };

            let asset_num = index + 1;
            let field_builder = Part::bytes(file_content)
                .file_name(file_name.to_string());

            // Add form fields for this asset
            form = form.part(format!("maven2.asset{}", asset_num), field_builder)
                .part(format!("maven2.asset{}.extension", asset_num), Part::text(extension));

            // Add classifier if present
            if let Some(classifier_str) = classifier {
                form = form.part(format!("maven2.asset{}.classifier", asset_num), Part::text(classifier_str));
            }
        }

        Ok(form)
    }

    async fn upload_all_files_with_retry(
        &self,
        url: &str,
        files: &[std::path::PathBuf],
        group_id: &str,
        artifact_id: &str,
        version: &str,
        component_id: &str,
        repository: &str,
    ) -> UploadResult {
        let mut last_error = String::new();

        for attempt in 1..=self.config.max_retries {
            debug!("Upload attempt {} for component {}", attempt, component_id);

            // Create multipart form with all assets
            let form = match self.create_multi_asset_multipart_form(files, group_id, artifact_id, version).await {
                Ok(form) => form,
                Err(e) => {
                    last_error = format!("Failed to create multipart form: {}", e);
                    warn!("Upload attempt {} failed for component {}: {}",
                          attempt, component_id, last_error);
                    continue;
                }
            };

            match self
                .client
                .post(url)
                .basic_auth(&self.username, Some(&self.password))
                .multipart(form)
                .send()
                .await
            {
                Ok(response) => {
                    if response.status().is_success() {
                        info!("Successfully uploaded component {} to repository {}",
                              component_id, repository);
                        return UploadResult {
                            success: true,
                            message: format!("Upload successful - {} files uploaded", files.len()),
                            component_id: component_id.to_string(),
                            repository: repository.to_string(),
                            skipped: false,
                            warning: false,
                            should_stop: false,
                        };
                    } else {
                        let status = response.status();
                        let error_text = response.text().await.unwrap_or_default();
                        last_error = format!("HTTP {}: {}", status, error_text);
                        warn!("Upload attempt {} failed for component {}: {}",
                              attempt, component_id, last_error);
                    }
                }
                Err(e) => {
                    last_error = format!("Network error: {}", e);
                    warn!("Upload attempt {} failed for component {}: {}",
                          attempt, component_id, last_error);
                }
            }

            if attempt < self.config.max_retries {
                info!("Retrying upload of component {} in {} seconds...",
                      component_id, self.config.retry_delay);
                sleep(Duration::from_secs(self.config.retry_delay)).await;
            }
        }

        error!("All upload attempts failed for component {}: {}", component_id, last_error);
        UploadResult {
            success: false,
            message: format!("Upload failed after {} attempts: {}",
                           self.config.max_retries, last_error),
            component_id: component_id.to_string(),
            repository: repository.to_string(),
            skipped: false,
            warning: false,
            should_stop: false, // Continue with next component after repeated failures
        }
    }

    async fn check_component_exists(
        &self,
        group_id: &str,
        artifact_id: &str,
        version: &str,
        repository: &str,
    ) -> Result<bool> {
        let group_path = group_id.replace('.', "/");

        let jar_url = format!(
            "{}/repository/{}/{}/{}/{}/{}-{}.jar",
            self.base_url, repository, group_path, artifact_id, version, artifact_id, version
        );

        let pom_url = format!(
            "{}/repository/{}/{}/{}/{}/{}-{}.pom",
            self.base_url, repository, group_path, artifact_id, version, artifact_id, version
        );

        // Check JAR first
        match self.client.head(&jar_url).send().await {
            Ok(response) => {
                if response.status() == StatusCode::OK {
                    return Ok(true);
                }
            }
            Err(_) => {}
        }

        // Check POM as fallback
        match self.client.head(&pom_url).send().await {
            Ok(response) => {
                if response.status() == StatusCode::OK {
                    return Ok(true);
                }
            }
            Err(_) => {}
        }

        Ok(false)
    }
}
