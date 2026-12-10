//! Download the original activity file.

use crate::{Coros, Error, Result, SportType};
use serde::Deserialize;
use std::io::Write;
use std::path::Path;
use url::Url;

/// A file format COROS can export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileType {
    /// CSV.
    Csv,
    /// GPX.
    Gpx,
    /// KML.
    Kml,
    /// TCX.
    Tcx,
    /// FIT (the original device file).
    Fit,
}

impl FileType {
    /// The numeric code COROS expects.
    pub fn code(self) -> u8 {
        match self {
            FileType::Csv => 0,
            FileType::Gpx => 1,
            FileType::Kml => 2,
            FileType::Tcx => 3,
            FileType::Fit => 4,
        }
    }
    /// File extension without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            FileType::Csv => "csv",
            FileType::Gpx => "gpx",
            FileType::Kml => "kml",
            FileType::Tcx => "tcx",
            FileType::Fit => "fit",
        }
    }
}

#[derive(Deserialize)]
struct LinkData {
    #[serde(rename = "fileUrl")]
    file_url: String,
}

impl Coros {
    /// Ask COROS for a temporary download link.
    pub async fn export_url(&self, label_id: &str, sport: SportType, ft: FileType) -> Result<Url> {
        if label_id.is_empty() {
            return Err(Error::InvalidInput("label_id is empty".into()));
        }
        let q = [
            ("labelId", label_id.to_string()),
            ("sportType", sport.code().to_string()),
            ("fileType", ft.code().to_string()),
        ];
        let d: LinkData = self
            .post_query("/activity/detail/download", &q, false)
            .await?;
        self.http().resolve(&d.file_url)
    }

    /// Download the file's bytes. The file request carries no COROS credentials.
    pub async fn download(
        &self,
        label_id: &str,
        sport: SportType,
        ft: FileType,
    ) -> Result<Vec<u8>> {
        let url = self.export_url(label_id, sport, ft).await?;
        crate::http::read_capped(self.http().fetch(&url).await?, crate::MAX_DOWNLOAD_BYTES).await
    }

    /// Stream the file to `path`; no partial file is left on error.
    pub async fn download_to(
        &self,
        label_id: &str,
        sport: SportType,
        ft: FileType,
        path: impl AsRef<Path>,
    ) -> Result<()> {
        let path = path.as_ref();
        let url = self.export_url(label_id, sport, ft).await?;
        let mut resp = self.http().fetch(&url).await?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".part");
        let tmp = std::path::PathBuf::from(tmp);
        let result: Result<()> = async {
            let mut f = std::fs::File::create(&tmp)?;
            let mut written = 0usize;
            while let Some(chunk) = resp.chunk().await? {
                written += chunk.len();
                if written > crate::MAX_DOWNLOAD_BYTES {
                    return Err(Error::TooLarge {
                        limit: crate::MAX_DOWNLOAD_BYTES,
                    });
                }
                f.write_all(&chunk)?;
            }
            f.flush()?;
            std::fs::rename(&tmp, path)?;
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        result
    }
}
