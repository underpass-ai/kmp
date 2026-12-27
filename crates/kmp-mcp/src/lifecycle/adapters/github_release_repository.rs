use reqwest::blocking::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::lifecycle::domain::engine_artifact::EngineArtifact;
use crate::lifecycle::domain::engine_target::EngineTarget;
use crate::lifecycle::domain::lexical_bridge_artifact::LexicalBridgeArtifact;
use crate::lifecycle::domain::lifecycle_error::LifecycleError;
use crate::lifecycle::domain::release_version::ReleaseVersion;
use crate::lifecycle::ports::release_repository::ReleaseRepository;

/// GitHub Releases adapter for immutable, checksummed KMP engines.
pub struct GithubReleaseRepository {
    client: Client,
    downloads: String,
}

impl GithubReleaseRepository {
    pub fn new() -> Result<Self, LifecycleError> {
        Self::with_downloads("https://github.com/underpass-ai/kmp/releases/download")
    }

    /// A repository whose assets are served under `downloads`, laid out as
    /// GitHub lays them out: `<downloads>/<tag>/<asset>`. The engine it
    /// yields is still verified against the checksum beside it.
    pub fn with_downloads(downloads: impl Into<String>) -> Result<Self, LifecycleError> {
        let client = Client::builder()
            .user_agent("kmp-lifecycle")
            .build()
            .map_err(|error| LifecycleError::Network(error.to_string()))?;
        Ok(Self {
            client,
            downloads: downloads.into(),
        })
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, LifecycleError> {
        self.client
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .and_then(reqwest::blocking::Response::bytes)
            .map(|bytes| bytes.to_vec())
            .map_err(|error| LifecycleError::Network(format!("could not download {url}: {error}")))
    }

    /// A response the caller must be able to tell apart from a network
    /// fault: a release that publishes no table is not a broken release.
    fn get_optional_bytes(&self, url: &str) -> Result<Option<Vec<u8>>, LifecycleError> {
        let response =
            self.client.get(url).send().map_err(|error| {
                LifecycleError::Network(format!("could not reach {url}: {error}"))
            })?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        response
            .error_for_status()
            .and_then(reqwest::blocking::Response::bytes)
            .map(|bytes| Some(bytes.to_vec()))
            .map_err(|error| LifecycleError::Network(format!("could not download {url}: {error}")))
    }

    fn download_url(&self, version: &ReleaseVersion, asset: &str) -> String {
        format!("{}/{}/{asset}", self.downloads, version.tag())
    }

    /// The published digest beside an asset, with the trailing filename that
    /// `sha256sum` writes stripped off.
    fn published_checksum(raw: Vec<u8>, asset: &str) -> Result<String, LifecycleError> {
        String::from_utf8(raw)
            .map_err(|error| LifecycleError::Network(error.to_string()))?
            .split_whitespace()
            .next()
            .map(str::to_string)
            .ok_or_else(|| LifecycleError::Network(format!("checksum for {asset} is empty")))
    }

    fn require_digest(bytes: &[u8], published: &str, asset: &str) -> Result<(), LifecycleError> {
        let actual = format!("{:x}", Sha256::digest(bytes));
        if published == actual {
            return Ok(());
        }
        Err(LifecycleError::Network(format!(
            "checksum mismatch for {asset}: published {published}, downloaded {actual}"
        )))
    }

    fn asset_name(version: &ReleaseVersion) -> Result<String, LifecycleError> {
        let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
        EngineTarget::for_platform(os, arch)
            .map(|target| target.asset_name(version))
            .ok_or_else(|| {
                LifecycleError::UnsupportedPlatform(format!(
                    "release {version} publishes no engine for {os}-{arch}; install it with cargo"
                ))
            })
    }
}

/// The table is one artifact for every platform, and every release
/// republishes it unchanged, so a client decides by digest rather than by
/// version. Changing this name changes where existing installations look.
const LEXICAL_BRIDGE_ASSET: &str = "kmp-lexical-bridge.kmpb";

impl ReleaseRepository for GithubReleaseRepository {
    fn latest(&self) -> Result<ReleaseVersion, LifecycleError> {
        let response = self
            .client
            .get("https://api.github.com/repos/underpass-ai/kmp/releases/latest")
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| LifecycleError::Network(error.to_string()))?;
        let body: Value = response
            .json()
            .map_err(|error| LifecycleError::Network(error.to_string()))?;
        let tag = body["tag_name"].as_str().ok_or_else(|| {
            LifecycleError::Network("latest GitHub release omitted tag_name".to_string())
        })?;
        ReleaseVersion::parse(tag)
    }

    fn engine(&self, version: &ReleaseVersion) -> Result<EngineArtifact, LifecycleError> {
        let asset = Self::asset_name(version)?;
        let base = self.download_url(version, &asset);
        let bytes = self.get_bytes(&base)?;
        let published =
            Self::published_checksum(self.get_bytes(&format!("{base}.sha256"))?, &asset)?;
        Self::require_digest(&bytes, &published, &asset)?;
        Ok(EngineArtifact::verified(version.clone(), bytes))
    }

    fn lexical_bridge_checksum(
        &self,
        version: &ReleaseVersion,
    ) -> Result<Option<String>, LifecycleError> {
        let url = self.download_url(version, &format!("{LEXICAL_BRIDGE_ASSET}.sha256"));
        match self.get_optional_bytes(&url)? {
            Some(raw) => Self::published_checksum(raw, LEXICAL_BRIDGE_ASSET).map(Some),
            None => Ok(None),
        }
    }

    fn lexical_bridge(
        &self,
        version: &ReleaseVersion,
        published: &str,
    ) -> Result<LexicalBridgeArtifact, LifecycleError> {
        let bytes = self.get_bytes(&self.download_url(version, LEXICAL_BRIDGE_ASSET))?;
        Self::require_digest(&bytes, published, LEXICAL_BRIDGE_ASSET)?;
        Ok(LexicalBridgeArtifact::verified(
            bytes,
            published.to_string(),
            format!("{LEXICAL_BRIDGE_ASSET} from {}", version.tag()),
        ))
    }
}
