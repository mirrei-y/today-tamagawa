use serde::Deserialize;
use std::fs;
use anyhow::Result;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub upload: UploadConfig,
}

#[derive(Deserialize, Clone)]
pub struct UploadConfig {
    pub passphrase: String,
}

impl Config {
    pub fn load() -> Result<Self> {
        let content = fs::read_to_string("data/config.toml")?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }
}
