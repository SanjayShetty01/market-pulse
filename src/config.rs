use serde::Deserialize;
use std::fs::File;

#[derive(Debug, Deserialize, Clone)]
pub struct StockConfig {
    pub name: String,
    pub ticker: String,
    pub threshold: f64,
    pub alert_emails: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    pub stocks: Vec<StockConfig>,
}

pub fn load_config(path: &str) -> Result<Config, String> {
    let file = File::open(path).map_err(|e| format!("Could not open {}: {}", path, e))?;
    serde_yaml::from_reader(file).map_err(|e| format!("Could not parse {}: {}", path, e))
}
