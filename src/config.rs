use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    time::Duration,
};

use color_eyre::{eyre::Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const APP_ID: &str = "tokenuse";
pub const DEFAULT_CURRENCY: &str = "USD";

pub const CURRENCY_RATES_URL: &str =
    "https://raw.githubusercontent.com/russmckendrick/tokenuse/refs/heads/main/costs/exchange-rates.json";
pub const FRANKFURTER_RATES_URL: &str = "https://api.frankfurter.dev/v2/rates?base=USD";
pub const FRANKFURTER_CURRENCIES_URL: &str = "https://api.frankfurter.dev/v2/currencies";

pub const DEFAULT_MCP_HTTP_PORT: u16 = 20151;

pub const DEFAULT_BACKGROUND_ALERT_MIN_COST_USD: f64 = 1.0;
pub const DEFAULT_BACKGROUND_ALERT_MIN_TOKENS: i64 = 100_000;
pub const DEFAULT_BACKGROUND_ALERT_MIN_CALLS: i64 = 25;
pub const DEFAULT_BACKGROUND_ALERT_COOLDOWN_MINUTES: i64 = 30;

const CONFIG_FILE_NAME: &str = "config.json";
const LOCAL_EXCHANGE_RATES_FILE_NAME: &str = "exchange-rates.json";
const LEGACY_LOCAL_RATES_FILE_NAME: &str = "rates.json";
const LOCAL_PRICING_UPSTREAM_FILE_NAME: &str = "pricing-upstream.json";
const LOCAL_PRICING_OVERRIDES_FILE_NAME: &str = "pricing-overrides.json";
const LEGACY_LOCAL_PRICING_FILE_NAME: &str = "pricing-snapshot.json";
const ARCHIVE_DB_FILE_NAME: &str = "archive.db";
const MCP_SALT_FILE_NAME: &str = "mcp-salt";
const MCP_TOKEN_FILE_NAME: &str = "mcp-token";
const TOKEN_USE_APP_DIR_NAME: &str = "Token Use App";
const LIMITS_DIR_NAME: &str = "limits";
const CLAUDE_CODE_LIMITS_FILE_NAME: &str = "claude-code.json";
const COPILOT_LIMITS_FILE_NAME: &str = "copilot.json";
const CLAUDE_SUBSCRIPTION_LIMITS_FILE_NAME: &str = "claude_subscription.json";
const CODEX_SUBSCRIPTION_LIMITS_FILE_NAME: &str = "codex_subscription.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPaths {
    pub dir: PathBuf,
    pub config_file: PathBuf,
    pub currency_rates_file: PathBuf,
    pub legacy_currency_rates_file: PathBuf,
    pub pricing_upstream_file: PathBuf,
    pub pricing_overrides_file: PathBuf,
    pub pricing_snapshot_file: PathBuf,
    pub archive_db_file: PathBuf,
    pub mcp_salt_file: PathBuf,
    pub mcp_token_file: PathBuf,
    pub token_use_app_dir: PathBuf,
    pub limits_dir: PathBuf,
    pub claude_code_limits_file: PathBuf,
    pub copilot_limits_file: PathBuf,
    pub claude_subscription_limits_file: PathBuf,
    pub codex_subscription_limits_file: PathBuf,
}

impl ConfigPaths {
    pub fn new(dir: PathBuf) -> Self {
        let limits_dir = dir.join(LIMITS_DIR_NAME);
        Self {
            config_file: dir.join(CONFIG_FILE_NAME),
            currency_rates_file: dir.join(LOCAL_EXCHANGE_RATES_FILE_NAME),
            legacy_currency_rates_file: dir.join(LEGACY_LOCAL_RATES_FILE_NAME),
            pricing_upstream_file: dir.join(LOCAL_PRICING_UPSTREAM_FILE_NAME),
            pricing_overrides_file: dir.join(LOCAL_PRICING_OVERRIDES_FILE_NAME),
            pricing_snapshot_file: dir.join(LEGACY_LOCAL_PRICING_FILE_NAME),
            archive_db_file: dir.join(ARCHIVE_DB_FILE_NAME),
            mcp_salt_file: dir.join(MCP_SALT_FILE_NAME),
            mcp_token_file: dir.join(MCP_TOKEN_FILE_NAME),
            token_use_app_dir: dir.join(TOKEN_USE_APP_DIR_NAME),
            claude_code_limits_file: limits_dir.join(CLAUDE_CODE_LIMITS_FILE_NAME),
            copilot_limits_file: limits_dir.join(COPILOT_LIMITS_FILE_NAME),
            claude_subscription_limits_file: limits_dir.join(CLAUDE_SUBSCRIPTION_LIMITS_FILE_NAME),
            codex_subscription_limits_file: limits_dir.join(CODEX_SUBSCRIPTION_LIMITS_FILE_NAME),
            limits_dir,
            dir,
        }
    }

    pub fn ensure_dir(&self) -> Result<()> {
        fs::create_dir_all(&self.dir).wrap_err_with(|| format!("create {}", self.dir.display()))?;
        fs::create_dir_all(&self.limits_dir)
            .wrap_err_with(|| format!("create {}", self.limits_dir.display()))?;
        fs::create_dir_all(&self.token_use_app_dir)
            .wrap_err_with(|| format!("create {}", self.token_use_app_dir.display()))?;
        Ok(())
    }
}

impl Default for ConfigPaths {
    fn default() -> Self {
        Self::new(default_config_dir())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UserConfig {
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub background_alerts: BackgroundAlertsConfig,
    #[serde(default)]
    pub desktop: DesktopConfig,
    #[serde(default)]
    pub mcp: McpConfig,
    /// Monthly subscription price per tool id (USD). Powers the plan-value
    /// line on Usage consoles; absent tools fall back to a detected-SKU
    /// default where one exists, otherwise show no plan value.
    #[serde(default)]
    pub plan_prices: BTreeMap<String, f64>,
    /// Coach prompt keys (`coach::text::prompt_key`) the user marked as not
    /// theirs - e.g. templated prompts from scripted tools. Prompt-quality
    /// rules skip matching turns.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub coach_ignored_prompts: BTreeSet<String>,
    #[serde(default)]
    pub overrides: BTreeMap<String, Value>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            currency: DEFAULT_CURRENCY.into(),
            background_alerts: BackgroundAlertsConfig::default(),
            desktop: DesktopConfig::default(),
            mcp: McpConfig::default(),
            plan_prices: BTreeMap::new(),
            coach_ignored_prompts: BTreeSet::new(),
            overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DesktopConfig {
    #[serde(default)]
    pub coach_alerts: bool,
    #[serde(default)]
    pub show_all_tools: bool,
    #[serde(default)]
    pub open_at_login: bool,
    #[serde(default = "default_show_dock_or_taskbar_icon")]
    pub show_dock_or_taskbar_icon: bool,
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            coach_alerts: false,
            show_all_tools: false,
            open_at_login: false,
            show_dock_or_taskbar_icon: default_show_dock_or_taskbar_icon(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpConfig {
    #[serde(default)]
    pub http_enabled: bool,
    #[serde(default = "default_mcp_http_port")]
    pub http_port: u16,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            http_enabled: false,
            http_port: DEFAULT_MCP_HTTP_PORT,
        }
    }
}

impl McpConfig {
    fn normalize(&mut self) {
        if self.http_port == 0 {
            self.http_port = DEFAULT_MCP_HTTP_PORT;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BackgroundAlertsConfig {
    #[serde(default = "default_background_alerts_enabled")]
    pub enabled: bool,
    #[serde(default = "default_background_alert_min_cost_usd")]
    pub min_cost_usd: f64,
    #[serde(default = "default_background_alert_min_tokens")]
    pub min_tokens: i64,
    #[serde(default = "default_background_alert_min_calls")]
    pub min_calls: i64,
    #[serde(default = "default_background_alert_cooldown_minutes")]
    pub cooldown_minutes: i64,
}

impl Default for BackgroundAlertsConfig {
    fn default() -> Self {
        Self {
            enabled: default_background_alerts_enabled(),
            min_cost_usd: default_background_alert_min_cost_usd(),
            min_tokens: default_background_alert_min_tokens(),
            min_calls: default_background_alert_min_calls(),
            cooldown_minutes: default_background_alert_cooldown_minutes(),
        }
    }
}

impl BackgroundAlertsConfig {
    pub fn normalize(&mut self) {
        if !self.min_cost_usd.is_finite() || self.min_cost_usd <= 0.0 {
            self.min_cost_usd = default_background_alert_min_cost_usd();
        }
        if self.min_tokens <= 0 {
            self.min_tokens = default_background_alert_min_tokens();
        }
        if self.min_calls <= 0 {
            self.min_calls = default_background_alert_min_calls();
        }
        if self.cooldown_minutes <= 0 {
            self.cooldown_minutes = default_background_alert_cooldown_minutes();
        }
    }

    pub fn min_tokens(&self) -> u64 {
        self.min_tokens.max(1) as u64
    }

    pub fn min_calls(&self) -> u64 {
        self.min_calls.max(1) as u64
    }

    pub fn cooldown(&self) -> Duration {
        Duration::from_secs((self.cooldown_minutes.max(1) as u64).saturating_mul(60))
    }
}

impl UserConfig {
    pub fn load(paths: &ConfigPaths) -> Result<Self> {
        if !paths.config_file.exists() {
            return Ok(Self::default());
        }

        let raw = fs::read_to_string(&paths.config_file)
            .wrap_err_with(|| format!("read {}", paths.config_file.display()))?;
        let mut config: Self = serde_json::from_str(&raw)
            .wrap_err_with(|| format!("parse {}", paths.config_file.display()))?;
        config.normalize();
        Ok(config)
    }

    pub fn load_or_create(paths: &ConfigPaths) -> Result<Self> {
        paths.ensure_dir()?;
        let config = Self::load(paths)?;
        if !paths.config_file.exists() {
            config.save(paths)?;
        }
        Ok(config)
    }

    pub fn save(&self, paths: &ConfigPaths) -> Result<()> {
        paths.ensure_dir()?;
        let mut config = self.clone();
        config.normalize();
        let mut pretty = serde_json::to_string_pretty(&config)?;
        pretty.push('\n');
        fs::write(&paths.config_file, pretty)
            .wrap_err_with(|| format!("write {}", paths.config_file.display()))?;
        Ok(())
    }

    pub fn set_currency(&mut self, code: &str) {
        self.currency = normalize_currency_code(code).unwrap_or_else(|| DEFAULT_CURRENCY.into());
    }

    fn normalize(&mut self) {
        self.currency =
            normalize_currency_code(&self.currency).unwrap_or_else(|| DEFAULT_CURRENCY.into());
        self.background_alerts.normalize();
        self.mcp.normalize();
        self.plan_prices
            .retain(|_, price| price.is_finite() && *price > 0.0);
    }
}

pub fn normalize_currency_code(code: &str) -> Option<String> {
    let normalized = code.trim().to_ascii_uppercase();
    if normalized.len() == 3 && normalized.chars().all(|c| c.is_ascii_uppercase()) {
        Some(normalized)
    } else {
        None
    }
}

fn default_currency() -> String {
    DEFAULT_CURRENCY.into()
}

fn default_background_alerts_enabled() -> bool {
    true
}

fn default_mcp_http_port() -> u16 {
    DEFAULT_MCP_HTTP_PORT
}

fn default_show_dock_or_taskbar_icon() -> bool {
    true
}

fn default_background_alert_min_cost_usd() -> f64 {
    DEFAULT_BACKGROUND_ALERT_MIN_COST_USD
}

fn default_background_alert_min_tokens() -> i64 {
    DEFAULT_BACKGROUND_ALERT_MIN_TOKENS
}

fn default_background_alert_min_calls() -> i64 {
    DEFAULT_BACKGROUND_ALERT_MIN_CALLS
}

fn default_background_alert_cooldown_minutes() -> i64 {
    DEFAULT_BACKGROUND_ALERT_COOLDOWN_MINUTES
}

fn default_config_dir() -> PathBuf {
    let base = dirs::config_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str) -> ConfigPaths {
        let dir = std::env::temp_dir().join(format!(
            "tokenuse-config-{}-{}",
            crate::tools::paths::test_run_id(),
            name
        ));
        ConfigPaths::new(dir)
    }

    #[test]
    fn config_paths_use_exchange_rates_with_legacy_rates_fallback() {
        let paths = temp_paths("cost-files");

        assert_eq!(
            paths
                .currency_rates_file
                .file_name()
                .and_then(|name| name.to_str()),
            Some("exchange-rates.json")
        );
        assert_eq!(
            paths
                .legacy_currency_rates_file
                .file_name()
                .and_then(|name| name.to_str()),
            Some("rates.json")
        );
        assert_eq!(
            paths
                .claude_code_limits_file
                .file_name()
                .and_then(|name| name.to_str()),
            Some("claude-code.json")
        );
        assert_eq!(
            paths
                .copilot_limits_file
                .file_name()
                .and_then(|name| name.to_str()),
            Some("copilot.json")
        );
    }

    #[test]
    fn default_config_includes_background_alert_thresholds() {
        let config = UserConfig::default();

        assert!(config.background_alerts.enabled);
        assert!(!config.desktop.coach_alerts);
        assert!(!config.desktop.show_all_tools);
        assert!(!config.desktop.open_at_login);
        assert!(config.desktop.show_dock_or_taskbar_icon);
        assert_eq!(
            config.background_alerts.min_cost_usd,
            DEFAULT_BACKGROUND_ALERT_MIN_COST_USD
        );
        assert_eq!(
            config.background_alerts.min_tokens,
            DEFAULT_BACKGROUND_ALERT_MIN_TOKENS
        );
        assert_eq!(
            config.background_alerts.min_calls,
            DEFAULT_BACKGROUND_ALERT_MIN_CALLS
        );
        assert_eq!(
            config.background_alerts.cooldown_minutes,
            DEFAULT_BACKGROUND_ALERT_COOLDOWN_MINUTES
        );
    }

    #[test]
    fn default_config_disables_mcp_http_on_the_default_port() {
        let config = UserConfig::default();

        assert!(!config.mcp.http_enabled);
        assert_eq!(config.mcp.http_port, DEFAULT_MCP_HTTP_PORT);
        assert_eq!(
            temp_paths("mcp-token")
                .mcp_token_file
                .file_name()
                .and_then(|name| name.to_str()),
            Some("mcp-token")
        );
    }

    #[test]
    fn mcp_config_loads_from_file_and_normalizes_port_zero() {
        let paths = temp_paths("custom-mcp");
        paths.ensure_dir().unwrap();
        std::fs::write(
            &paths.config_file,
            r#"{
  "mcp": {
    "http_enabled": true,
    "http_port": 0
  }
}
"#,
        )
        .unwrap();

        let config = UserConfig::load(&paths).unwrap();

        assert!(config.mcp.http_enabled);
        assert_eq!(config.mcp.http_port, DEFAULT_MCP_HTTP_PORT);

        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn legacy_config_without_mcp_section_still_parses() {
        let paths = temp_paths("legacy-no-mcp");
        paths.ensure_dir().unwrap();
        std::fs::write(&paths.config_file, "{\n  \"currency\": \"EUR\"\n}\n").unwrap();

        let config = UserConfig::load(&paths).unwrap();

        assert_eq!(config.currency, "EUR");
        assert!(!config.mcp.http_enabled);
        assert_eq!(config.mcp.http_port, DEFAULT_MCP_HTTP_PORT);

        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn custom_background_alert_config_loads_from_file() {
        let paths = temp_paths("custom-alerts");
        paths.ensure_dir().unwrap();
        std::fs::write(
            &paths.config_file,
            r#"{
  "currency": "GBP",
  "background_alerts": {
    "enabled": false,
    "min_cost_usd": 2.5,
    "min_tokens": 250000,
    "min_calls": 50,
    "cooldown_minutes": 45
  }
}
"#,
        )
        .unwrap();

        let config = UserConfig::load(&paths).unwrap();

        assert_eq!(config.currency, "GBP");
        assert!(!config.desktop.show_all_tools);
        assert!(!config.desktop.open_at_login);
        assert!(config.desktop.show_dock_or_taskbar_icon);
        assert!(!config.background_alerts.enabled);
        assert_eq!(config.background_alerts.min_cost_usd, 2.5);
        assert_eq!(config.background_alerts.min_tokens, 250_000);
        assert_eq!(config.background_alerts.min_calls, 50);
        assert_eq!(config.background_alerts.cooldown_minutes, 45);

        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn custom_desktop_config_loads_from_file() {
        let paths = temp_paths("custom-desktop");
        paths.ensure_dir().unwrap();
        std::fs::write(
            &paths.config_file,
            r#"{
  "desktop": {
    "open_at_login": true,
    "show_dock_or_taskbar_icon": false
  }
}
"#,
        )
        .unwrap();

        let config = UserConfig::load(&paths).unwrap();

        assert!(!config.desktop.show_all_tools);
        let mut config = config;
        config.desktop.show_all_tools = true;
        config.save(&paths).unwrap();
        let config = UserConfig::load(&paths).unwrap();
        assert!(config.desktop.show_all_tools);
        assert!(config.desktop.open_at_login);
        assert!(!config.desktop.show_dock_or_taskbar_icon);

        let _ = std::fs::remove_dir_all(paths.dir);
    }

    #[test]
    fn invalid_background_alert_values_fall_back_to_defaults() {
        let paths = temp_paths("invalid-alerts");
        paths.ensure_dir().unwrap();
        std::fs::write(
            &paths.config_file,
            r#"{
  "currency": "usd",
  "background_alerts": {
    "enabled": true,
    "min_cost_usd": -1.0,
    "min_tokens": -20,
    "min_calls": 0,
    "cooldown_minutes": -5
  }
}
"#,
        )
        .unwrap();

        let config = UserConfig::load(&paths).unwrap();

        assert_eq!(config.currency, "USD");
        assert_eq!(
            config.background_alerts.min_cost_usd,
            DEFAULT_BACKGROUND_ALERT_MIN_COST_USD
        );
        assert_eq!(
            config.background_alerts.min_tokens,
            DEFAULT_BACKGROUND_ALERT_MIN_TOKENS
        );
        assert_eq!(
            config.background_alerts.min_calls,
            DEFAULT_BACKGROUND_ALERT_MIN_CALLS
        );
        assert_eq!(
            config.background_alerts.cooldown_minutes,
            DEFAULT_BACKGROUND_ALERT_COOLDOWN_MINUTES
        );

        let _ = std::fs::remove_dir_all(paths.dir);
    }
}
