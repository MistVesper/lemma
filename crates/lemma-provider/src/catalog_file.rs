use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};

use crate::model_registry::ModelRegistry;
use crate::models_dev::MODELS_DEV_URL;

/// Version of the JSON form of [`CatalogFile`], raised whenever that form or the metadata read
/// from models.dev changes. A file with another version is ignored, so its entity tag cannot keep
/// metadata read by an older build.
const SCHEMA_VERSION: u32 = 1;

static BUNDLED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/models_dev_snapshot.json.gz"));

/// A model registry with the download it came from, as stored in the snapshot bundled with this
/// crate and in `cache/model_registry.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogFile {
    schema_version: u32,
    source_url: String,
    /// When the registry was downloaded from models.dev, stored in whole Unix seconds.
    #[serde(with = "unix_seconds")]
    pub fetched_at: SystemTime,
    /// Entity tag of the download, when models.dev sent one.
    pub etag: Option<String>,
    /// The registry read from the download.
    pub registry: Arc<ModelRegistry>,
}

impl CatalogFile {
    /// A catalog in the current schema whose registry models.dev served at `fetched_at`.
    #[must_use]
    pub fn new(registry: Arc<ModelRegistry>, fetched_at: SystemTime, etag: Option<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            source_url: MODELS_DEV_URL.to_owned(),
            fetched_at,
            etag,
            registry,
        }
    }

    /// Reads a catalog from its JSON form.
    ///
    /// # Errors
    ///
    /// [`io::ErrorKind::InvalidData`] when `json` is no catalog, has another schema version or
    /// source URL, has an entity tag that no HTTP header can carry, or lists no provider.
    pub fn from_json(json: &[u8]) -> io::Result<Self> {
        let file: Self = serde_json::from_slice(json)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if file.schema_version != SCHEMA_VERSION {
            return Err(invalid(format!(
                "schema version {} is not {SCHEMA_VERSION}",
                file.schema_version
            )));
        }
        if file.source_url != MODELS_DEV_URL {
            return Err(invalid(format!("unknown source {}", file.source_url)));
        }
        if let Some(etag) = &file.etag
            && !is_header_text(etag)
        {
            return Err(invalid(format!("invalid entity tag {etag:?}")));
        }
        if file.registry.providers.is_empty() {
            return Err(invalid("no provider".to_owned()));
        }
        Ok(file)
    }

    /// Reads the catalog stored at `path`.
    pub(crate) fn read(path: &Path) -> io::Result<Self> {
        Self::from_json(&fs::read(path)?)
    }

    /// Decompresses the snapshot bundled with this crate.
    pub(crate) fn bundled() -> io::Result<Self> {
        let mut json = Vec::new();
        GzDecoder::new(BUNDLED).read_to_end(&mut json)?;
        Self::from_json(&json)
    }
}

/// Whether `value` is non-empty and holds only printable ASCII.
fn is_header_text(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| matches!(byte, 0x20..=0x7e))
}

fn invalid(detail: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, detail)
}

mod unix_seconds {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use serde::de::Error as _;
    use serde::ser::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(
        time: &SystemTime,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let elapsed = time.duration_since(UNIX_EPOCH).map_err(S::Error::custom)?;
        serializer.serialize_u64(elapsed.as_secs())
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<SystemTime, D::Error> {
        let seconds = u64::deserialize(deserializer)?;
        UNIX_EPOCH
            .checked_add(Duration::from_secs(seconds))
            .ok_or_else(|| D::Error::custom("time out of range"))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::{CatalogFile, SCHEMA_VERSION};

    #[test]
    fn the_bundled_snapshot_has_the_current_schema_and_lists_models() -> io::Result<()> {
        let bundled = CatalogFile::bundled()?;

        assert_eq!(bundled.schema_version, SCHEMA_VERSION);
        assert!(
            bundled
                .registry
                .providers
                .iter()
                .all(|provider| !provider.models.is_empty()),
            "every provider lists a model"
        );
        Ok(())
    }
}
