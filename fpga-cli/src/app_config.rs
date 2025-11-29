use serde::Deserialize;
use std::path::PathBuf;
use anyhow::{Context, Result};
use std::fs;
use std::collections::HashMap;

#[derive(Debug, Deserialize, Clone)]
pub struct AppConfig {
    // We moved SPI/CS to top level based on your suggestion that they are global
    pub spi: Option<SpiConfigEntry>,
    pub cs: Option<CsConfigEntry>,
    pub defaults: Option<GlobalDefaults>,

    // New section for named byte sequences
    // Example: { "init": "0x01,0x02", "ping": "AA BB" }
    pub commands: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct SpiConfigEntry {
    pub device: Option<String>,
    pub speed_hz: Option<u32>,
    pub msb_first: Option<bool>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct CsConfigEntry {
    pub pin: Option<u32>,
    pub chip: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct GlobalDefaults {
    pub reset_pin: Option<u32>,
    pub reset_chip: Option<String>,
    pub intr_pin: Option<u32>,
    pub intr_chip: Option<String>,
}

impl AppConfig {
    pub fn load(cli_path: Option<&PathBuf>) -> Result<Self> {
        let config_path = if let Some(path) = cli_path {
            if !path.exists() {
                anyhow::bail!("Config file not found at: {:?}", path);
            }
            path.clone()
        } else {
            let mut path = std::env::current_exe().context("Failed to get current exe path")?;
            path.pop();
            path.push("fpga_config.yaml");

            if !path.exists() {
                // Return empty config
                return Ok(AppConfig {
                    spi: None, cs: None, defaults: None, commands: None
                });
            }
            path
        };

        let content = fs::read_to_string(&config_path)
            .context(format!("Failed to read config file {:?}", config_path))?;

        let config: AppConfig = serde_yaml::from_str(&content)
            .context("Failed to parse YAML config")?;

        Ok(config)
    }
}
