use anyhow::{anyhow, Result};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct MavenComponent {
    pub group_id: String,
    pub artifact_id: String,
    pub version: String,
    pub files: Vec<PathBuf>,
    pub packaging: String,
}

#[derive(Debug, Clone)]
pub enum RepositoryPathType {
    VersionDirectory,
    ArtifactDirectory,
    GroupDirectory,
    RootDirectory,
}

pub struct MavenRepositoryScanner {
    repository_path: PathBuf,
}

impl MavenRepositoryScanner {
    pub fn new<P: AsRef<Path>>(repository_path: P) -> Result<Self> {
        let path = repository_path.as_ref().to_path_buf();
        if !path.exists() {
            return Err(anyhow!("Repository path does not exist: {}", path.display()));
        }

        Ok(Self { repository_path: path })
    }

    pub fn scan_repository(&self) -> Result<Vec<MavenComponent>> {
        let path_type = self.determine_path_type(&self.repository_path);

        info!("Scanning repository as {:?}", path_type);

        let components = match path_type {
            RepositoryPathType::VersionDirectory => {
                if let Some(component) = self.scan_version_directory(&self.repository_path)? {
                    vec![component]
                } else {
                    vec![]
                }
            }
            RepositoryPathType::ArtifactDirectory => {
                self.scan_artifact_directory(&self.repository_path)?
            }
            RepositoryPathType::GroupDirectory | RepositoryPathType::RootDirectory => {
                self.scan_all_versions(&self.repository_path)?
            }
        };

        info!("Found {} Maven components", components.len());
        Ok(components)
    }

    fn determine_path_type(&self, path: &Path) -> RepositoryPathType {
        if self.is_version_directory(path) {
            RepositoryPathType::VersionDirectory
        } else if self.is_artifact_directory(path) {
            RepositoryPathType::ArtifactDirectory
        } else if self.is_group_directory(path) {
            RepositoryPathType::GroupDirectory
        } else {
            RepositoryPathType::RootDirectory
        }
    }

    fn is_version_directory(&self, path: &Path) -> bool {
        if !path.is_dir() {
            return false;
        }

        let version_name = path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        // Check if directory name matches Maven version pattern
        let has_dot = version_name.contains('.');
        let has_dash = version_name.contains('-');

        // Maven versions can have various formats:
        // - 1.0.0 (numeric with dots)
        // - 1.0.0-RELEASE (with dash)
        // - 1.0.0.Final (with letters after dots)
        // - 4.1.117.Final (our case)
        let all_valid_chars = version_name.chars().all(|c| c.is_numeric() || c == '.' || c.is_alphabetic() || c == '-');

        // Debug each character
        let invalid_chars: Vec<char> = version_name.chars()
            .filter(|c| !(c.is_numeric() || *c == '.' || c.is_alphabetic() || *c == '-'))
            .collect();

              // Maven versions can have various formats:
        // - 1.0.0 (numeric with dots)
        // - 1.0.0-RELEASE (with dash)
        // - 1.0.0.Final (with letters after dots)
        // - 39 (pure numeric version)
        // - 4.1.117.Final (our case)
        let is_version = (has_dot || version_name.chars().all(|c| c.is_numeric())) && all_valid_chars;

        debug!("Checking if '{}' is a version directory: name='{}', has_dot={}, has_dash={}, all_valid_chars={}, invalid_chars={:?}, is_version={}",
               path.display(), version_name, has_dot, has_dash, all_valid_chars, invalid_chars, is_version);

        if !is_version {
            return false;
        }

        let has_maven_files = fs::read_dir(path).map(|entries| {
            let count = entries
                .filter_map(|e| e.ok())
                .filter(|entry| {
                    let file_name = entry.file_name();
                    let file_name_str = file_name.to_str().unwrap_or("");
                    file_name_str.ends_with(".pom") ||
                    file_name_str.ends_with(".jar") ||
                    file_name_str.ends_with(".war") ||
                    file_name_str.ends_with(".ear")
                }).count();
            debug!("Found {} Maven files in {}", count, path.display());
            count > 0
        }).unwrap_or(false);

        debug!("Version directory check for '{}': {}", path.display(), has_maven_files);
        has_maven_files
    }

    fn is_artifact_directory(&self, path: &Path) -> bool {
        if !path.is_dir() {
            return false;
        }

        fs::read_dir(path).map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .any(|entry| {
                    let sub_path = entry.path();
                    sub_path.is_dir() &&
                    self.is_version_directory(&sub_path)
                })
        }).unwrap_or(false)
    }

    fn is_group_directory(&self, path: &Path) -> bool {
        if !path.is_dir() {
            return false;
        }

        fs::read_dir(path).map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .any(|entry| {
                    let sub_path = entry.path();
                    sub_path.is_dir() && (
                        self.is_artifact_directory(&sub_path) ||
                        self.is_group_directory(&sub_path)
                    )
                })
        }).unwrap_or(false)
    }

    fn scan_version_directory(&self, version_dir: &Path) -> Result<Option<MavenComponent>> {
        let parent_dir = version_dir.parent()
            .ok_or_else(|| anyhow!("Cannot determine parent directory"))?;
        let artifact_dir = parent_dir;

        let artifact_id = artifact_dir.file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| anyhow!("Cannot determine artifact ID"))?;

        let version = version_dir.file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| anyhow!("Cannot determine version"))?;

        // 尝试从POM文件解析groupId
        let group_id = if let Some(pom_file) = self.find_pom_file(version_dir, artifact_id) {
            self.parse_group_id_from_pom(&pom_file)
                .unwrap_or_else(|| {
                    warn!("Could not parse groupId from POM, using path analysis");
                    self.extract_group_id_enhanced(artifact_dir)
                        .unwrap_or_else(|_| "unknown".to_string())
                })
        } else {
            self.extract_group_id_enhanced(artifact_dir)
                .unwrap_or_else(|_| "unknown".to_string())
        };

        let mut files = Vec::new();

        for entry in fs::read_dir(version_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_file() {
                let file_name = path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");

                // Include Maven-related files, but exclude checksum files and other metadata
                if (file_name.ends_with(".pom") ||
                    file_name.ends_with(".jar") ||
                    file_name.ends_with(".war") ||
                    file_name.ends_with(".ear") ||
                    file_name.ends_with("-sources.jar") ||
                    file_name.ends_with("-javadoc.jar")) &&
                   !file_name.ends_with(".sha1") &&
                   !file_name.ends_with(".sha256") &&
                   !file_name.ends_with(".sha512") &&
                   !file_name.ends_with(".md5") &&
                   !file_name.starts_with("_remote") &&
                   !file_name.ends_with(".lastUpdated") {

                    files.push(path);
                }
            }
        }

        if files.is_empty() {
            return Ok(None);
        }

        // Determine packaging type
        let packaging = self.determine_packaging(&files);

        Ok(Some(MavenComponent {
            group_id,
            artifact_id: artifact_id.to_string(),
            version: version.to_string(),
            files,
            packaging,
        }))
    }

    fn find_pom_file(&self, version_dir: &Path, artifact_id: &str) -> Option<PathBuf> {
        let version = version_dir.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        let pom_candidates = vec![
            format!("{}-{}.pom", artifact_id, version),
            format!("{}.pom", artifact_id),
        ];

        for pom_name in pom_candidates {
            let pom_path = version_dir.join(&pom_name);
            if pom_path.exists() {
                return Some(pom_path);
            }
        }

        None
    }

    fn parse_group_id_from_pom(&self, pom_path: &Path) -> Option<String> {
        let content = fs::read_to_string(pom_path).ok()?;

        // Simple regex-based parsing for groupId
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with("<groupId>") && line.ends_with("</groupId>") {
                let group_id = line.trim_start_matches("<groupId>")
                                  .trim_end_matches("</groupId>")
                                  .trim();
                return Some(group_id.to_string());
            }
        }

        None
    }

    fn determine_packaging(&self, files: &[PathBuf]) -> String {
        for file in files {
            let file_name = file.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("");
            if file_name.ends_with(".war") {
                return "war".to_string();
            } else if file_name.ends_with(".ear") {
                return "ear".to_string();
            } else if file_name.ends_with(".pom") {
                continue; // Skip POM for packaging determination
            } else {
                return "jar".to_string();
            }
        }
        "jar".to_string() // Default
    }

    fn scan_artifact_directory(&self, artifact_dir: &Path) -> Result<Vec<MavenComponent>> {
        let mut components = Vec::new();

        for entry in WalkDir::new(artifact_dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_dir()) {

            if self.is_version_directory(entry.path()) {
                if let Some(component) = self.scan_version_directory(entry.path())? {
                    components.push(component);
                }
            }
        }

        Ok(components)
    }

    fn scan_all_versions(&self, base_path: &Path) -> Result<Vec<MavenComponent>> {
        let mut components = Vec::new();

        info!("Walking directory tree starting from: {}", base_path.display());
        for entry in WalkDir::new(base_path)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_dir()) {

            let path = entry.path();
            debug!("Checking directory: {}", path.display());

            if self.is_version_directory(path) {
                debug!("Found version directory: {}", path.display());
                if let Some(component) = self.scan_version_directory(path)? {
                    debug!("Found component: {}:{}", component.group_id, component.artifact_id);
                    components.push(component);
                }
            }
        }

        Ok(components)
    }

    fn extract_group_id_enhanced(&self, artifact_dir: &Path) -> Result<String> {
        let mut path_parts = Vec::new();
        let mut current = artifact_dir.parent();

        // Walk up the directory tree to collect group path
        while let Some(dir) = current {
            let dir_name = dir.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");

            // Stop if we've hit repository root or Maven repository markers
            if dir == self.repository_path ||
               dir_name == "repository" ||
               dir_name == "maven" {
                break;
            }

            path_parts.push(dir_name.to_string());
            current = dir.parent();

            // Safety check to prevent infinite loops
            if path_parts.len() > 20 {
                warn!("Path too deep, stopping group ID extraction");
                break;
            }
        }

        if path_parts.is_empty() {
            return Err(anyhow!("Cannot determine group ID - empty path parts"));
        }

        // Reverse to get correct order (repository root to artifact)
        path_parts.reverse();

        // Remove the artifact directory itself
        path_parts.pop();

        if path_parts.is_empty() {
            return Err(anyhow!("Cannot determine group ID - no group parts found"));
        }

        let group_id = path_parts.join(".");
        debug!("Extracted group_id from path: {}", group_id);
        Ok(group_id)
    }

    fn extract_group_id(&self, artifact_dir: &Path) -> Result<String> {
        self.extract_group_id_enhanced(artifact_dir)
    }

    fn extract_group_id_from_path(&self, _start_path: &Path) -> Result<String> {
        // 这个方法在新架构中不再需要，因为我们有了增强的extract_group_id_enhanced
        unimplemented!("Use extract_group_id_enhanced instead")
    }

    fn smart_extract_group_id(&self, version_dir: &Path, _scan_root: &Path) -> Result<String> {
        let artifact_dir = version_dir.parent()
            .ok_or_else(|| anyhow!("Cannot determine artifact directory"))?;

        self.extract_group_id_enhanced(artifact_dir)
    }

    pub fn print_scan_summary(&self, components: &[MavenComponent]) {
        println!("Maven Repository Scan Summary:");
        println!("  Repository path: {}", self.repository_path.display());
        println!("  Components found: {}", components.len());

        if components.is_empty() {
            println!("  No Maven components found in the specified path.");
            return;
        }

        // Log component details at DEBUG level
        debug!("Components found:");
        for (i, component) in components.iter().enumerate() {
            debug!("  {}. {}:{}:{} ({} files) [{}]",
                i + 1,
                component.group_id,
                component.artifact_id,
                component.version,
                component.files.len(),
                component.packaging,
            );
        }

        // 统计信息
        let total_files: usize = components.iter().map(|c| c.files.len()).sum();
        let unique_groups: std::collections::HashSet<_> = components.iter()
            .map(|c| &c.group_id)
            .collect();
        let packagings: std::collections::HashMap<_, usize> = components.iter()
            .map(|c| (&c.packaging, 1))
            .collect();

        info!("Scan Statistics:");
        info!("  Total files: {}", total_files);
        info!("  Unique groups: {}", unique_groups.len());
        info!("  Packaging types: {:?}", packagings);
    }
}