use indicatif::{ProgressBar, ProgressStyle};
use tracing::info;
use crate::uploader::UploadResult;

pub struct UploadProgressTracker {
    progress_bar: ProgressBar,
    pub failed_results: Vec<UploadResult>,
    pub skipped_results: Vec<UploadResult>,
    successful_count: usize,
}

impl UploadProgressTracker {
    pub fn new() -> Self {
        Self {
            progress_bar: ProgressBar::new(0),
            failed_results: Vec::new(),
            skipped_results: Vec::new(),
            successful_count: 0,
        }
    }

    pub fn start_upload(&mut self, total_components: usize) {
        self.progress_bar = ProgressBar::new(total_components as u64);
        self.progress_bar.set_style(
            ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
                .unwrap()
                .progress_chars("#>-")
        );
        self.progress_bar.set_message("Uploading Maven components...");
    }

    pub fn add_result(&mut self, result: UploadResult) {
        self.progress_bar.inc(1);

        if result.success && !result.skipped {
            self.successful_count += 1;
        } else if result.skipped {
            self.skipped_results.push(result);
        } else {
            self.failed_results.push(result);
        }
    }

    pub fn finish_upload(self) -> UploadSummary {
        self.progress_bar.finish_with_message("Upload completed");

        // Print failed uploads
        if !self.failed_results.is_empty() {
            println!("\nFailed uploads:");
            for result in &self.failed_results {
                println!("  ❌ {}: {}", result.component_id, result.message);
            }
        }

        // Print skipped uploads
        if !self.skipped_results.is_empty() {
            println!("\nSkipped uploads:");
            for result in &self.skipped_results {
                println!("  ⏭️  {}: {}", result.component_id, result.message);
            }
        }

        let total_components = self.successful_count + self.failed_results.len() + self.skipped_results.len();
        let summary = UploadSummary {
            total_components,
            successful_uploads: self.successful_count,
            skipped_uploads: self.skipped_results.len(),
            failed_uploads: self.failed_results.len(),
        };

        // Print summary
        println!("\nUpload Summary:");
        println!("  Total components: {}", summary.total_components);
        println!("  Successful uploads: {}", summary.successful_uploads);
        println!("  Skipped uploads: {}", summary.skipped_uploads);
        println!("  Failed uploads: {}", summary.failed_uploads);

        if summary.failed_uploads == 0 {
            println!("  ✅ All components processed successfully!");
        } else {
            println!("  ⚠️  Some components failed to upload");
        }

        info!("Upload completed. Total: {}, Success: {}, Skipped: {}, Failed: {}",
              summary.total_components, summary.successful_uploads,
              summary.skipped_uploads, summary.failed_uploads);

        summary
    }
}

#[derive(Debug)]
pub struct UploadSummary {
    pub total_components: usize,
    pub successful_uploads: usize,
    pub skipped_uploads: usize,
    pub failed_uploads: usize,
}

impl Default for UploadProgressTracker {
    fn default() -> Self {
        Self::new()
    }
}