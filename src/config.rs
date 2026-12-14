use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub music_dirs: Vec<String>,
    pub bind_addr: String,
    pub db_path: String,
    #[serde(default = "default_static_dir")]
    pub static_dir: String,
    #[serde(default = "default_true")]
    pub online_lyrics: bool,
    #[serde(default = "default_scan_interval")]
    pub scan_interval_secs: u64,
    #[serde(default)]
    pub lastfm_api_key: Option<String>,
    #[serde(default)]
    pub lastfm_api_secret: Option<String>,
    #[serde(default = "default_true")]
    pub ytm_enabled: bool,
    #[serde(default)]
    pub ytm_visibility: Visibility,
    #[serde(default = "artist_exceptions")]
    pub ytm_artist_exceptions: Vec<String>,
    #[serde(default = "default_ytdlp_path")]
    pub ytdlp_path: String,
    #[serde(default = "default_ytm_cache_dir")]
    pub ytm_cache_dir: String,
    /// Upper bound for the YouTube Music audio cache; the oldest files are
    /// evicted first. 0 disables caching (streams are only proxied).
    #[serde(default = "default_ytm_cache_max_mb")]
    pub ytm_cache_max_mb: u64,
    /// Optional proxy for YouTube Music (e.g. `socks5h://host:1080` or
    /// `http://host:3128`), used by both InnerTube requests and yt-dlp.
    #[serde(default)]
    pub ytm_proxy: Option<String>,
    /// Base URL of the optional `ytmusicapi` sidecar (e.g.
    /// `http://127.0.0.1:8791`). When set, album/artist metadata and genre
    /// tags come from it; InnerTube stays as the fallback.
    #[serde(default)]
    pub ytm_sidecar_url: Option<String>,
    /// ListenBrainz API base URL. Only worth overriding for self-hosted
    /// MirrorBrainz-style deployments or tests.
    #[serde(default = "default_lb_url")]
    pub listenbrainz_url: String,
    /// Общий сервисный токен сервера. Нужен, чтобы включать lb-radio подборки
    /// (смесь «по вашему вкусу») для пользователей без своего аккаунта
    /// ListenBrainz. Персональные токены задаются в профиле каждого юзера.
    #[serde(default)]
    pub listenbrainz_service_token: Option<String>,
    /// Как часто (в часах) сервер обновляет рекомендательные плейлисты.
    #[serde(default = "default_recs_refresh_hours")]
    pub recs_refresh_hours: u64,
    /// Период опроса очереди скробблов воркером ListenBrainz (секунды).
    #[serde(default = "default_scrobble_sync_secs")]
    pub scrobble_sync_secs: u64,
    /// Как часто (в секундах) сервер сверяет лайки и плейлисты библиотеки
    /// профилей с аккаунтами YouTube Music. Обмен идёт инкрементально, поэтому
    /// запуск обычно стоит один запрос к библиотеке. 0 отключает сверку.
    #[serde(default = "default_ytm_sync_secs")]
    pub ytm_sync_secs: u64,
    /// Настройки волны Live: режим по умолчанию и доли источников.
    #[serde(default)]
    pub live: LiveConfig,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiveConfig {
    /// Режим по умолчанию для новых сессий волны.
    #[serde(default)]
    pub default_mode: Option<String>,
    #[serde(default)]
    pub familiar: Option<LiveShares>,
    #[serde(default)]
    pub mixed: Option<LiveShares>,
    #[serde(default)]
    pub discover: Option<LiveShares>,
    #[serde(default)]
    pub popular: Option<LiveShares>,
}

impl LiveConfig {
    pub fn shares(&self, mode: &str) -> Option<&LiveShares> {
        match mode {
            "familiar" => self.familiar.as_ref(),
            "mixed" => self.mixed.as_ref(),
            "discover" => self.discover.as_ref(),
            "popular" => self.popular.as_ref(),
            _ => None,
        }
    }
}

/// Доли источников волны; незаданное поле остаётся дефолтным.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiveShares {
    #[serde(default)]
    pub library: Option<f64>,
    #[serde(default)]
    pub forgotten: Option<f64>,
    #[serde(default)]
    pub ytm_radio: Option<f64>,
    #[serde(default)]
    pub listenbrainz: Option<f64>,
    #[serde(default)]
    pub explore: Option<f64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Interacted,
    All,
}
pub fn artist_exceptions() -> Vec<String> {
    [
        "Tyler, The Creator",
        "Earth, Wind & Fire",
        "Crosby, Stills & Nash",
    ]
    .map(String::from)
    .to_vec()
}
fn default_ytm_sync_secs() -> u64 {
    900
}

fn default_lb_url() -> String {
    "https://api.listenbrainz.org".to_string()
}

fn default_recs_refresh_hours() -> u64 {
    6
}

fn default_scrobble_sync_secs() -> u64 {
    45
}

fn default_true() -> bool {
    true
}

fn default_scan_interval() -> u64 {
    300
}

fn default_static_dir() -> String {
    "static".to_string()
}

fn default_ytdlp_path() -> String {
    "yt-dlp".to_string()
}

fn default_ytm_cache_dir() -> String {
    "cache/ytm".to_string()
}

fn default_ytm_cache_max_mb() -> u64 {
    1024
}

impl Default for Config {
    fn default() -> Self {
        Self {
            music_dirs: vec!["/music".to_string()],
            bind_addr: "0.0.0.0:4533".to_string(),
            db_path: "./rustream.db".to_string(),
            static_dir: default_static_dir(),
            online_lyrics: true,
            scan_interval_secs: default_scan_interval(),
            lastfm_api_key: None,
            lastfm_api_secret: None,
            ytm_enabled: true,
            ytm_visibility: Visibility::default(),
            ytm_artist_exceptions: artist_exceptions(),
            ytdlp_path: default_ytdlp_path(),
            ytm_cache_dir: default_ytm_cache_dir(),
            ytm_cache_max_mb: default_ytm_cache_max_mb(),
            ytm_proxy: None,
            ytm_sidecar_url: None,
            listenbrainz_url: default_lb_url(),
            listenbrainz_service_token: None,
            recs_refresh_hours: default_recs_refresh_hours(),
            scrobble_sync_secs: default_scrobble_sync_secs(),
            ytm_sync_secs: default_ytm_sync_secs(),
            live: LiveConfig::default(),
        }
    }
}

/// `RUSTREAM_CONFIG` overrides the config location (default `./config.toml`).
pub fn config_path() -> PathBuf {
    std::env::var_os("RUSTREAM_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("config.toml"))
}

pub fn load() -> Result<Config> {
    let path = config_path();
    let mut config = match std::fs::read_to_string(&path) {
        Ok(content) => toml::from_str(&content)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            tracing::info!("{} not found, using defaults", path.display());
            Config::default()
        }
        Err(error) => return Err(error.into()),
    };

    for (var, field) in [
        ("RUSTREAM_BIND", &mut config.bind_addr),
        ("RUSTREAM_DB_PATH", &mut config.db_path),
        ("RUSTREAM_STATIC_DIR", &mut config.static_dir),
        ("RUSTREAM_YTDLP", &mut config.ytdlp_path),
    ] {
        if let Ok(value) = std::env::var(var) {
            if !value.trim().is_empty() {
                *field = value;
            }
        }
    }
    if let Ok(value) = std::env::var("RUSTREAM_YTM_PROXY") {
        config.ytm_proxy = Some(value).filter(|value| !value.trim().is_empty());
    }
    if let Ok(value) = std::env::var("RUSTREAM_YTM_SIDECAR_URL") {
        config.ytm_sidecar_url = Some(value).filter(|value| !value.trim().is_empty());
    }
    if let Ok(value) = std::env::var("RUSTREAM_LISTENBRAINZ_TOKEN") {
        config.listenbrainz_service_token = Some(value).filter(|value| !value.trim().is_empty());
    }
    if let Ok(value) = std::env::var("RUSTREAM_YTM_SYNC_SECS") {
        if let Ok(secs) = value.trim().parse() {
            config.ytm_sync_secs = secs;
        }
    }
    Ok(config)
}

/// Rewrite selected top-level keys in the config file without touching
/// comments or the rest of the file. Empty values remove the line entirely.
pub fn write_values(fallback: &Config, values: &[(&str, &str)]) -> Result<(), String> {
    let path = config_path();
    let mut original = std::fs::read_to_string(&path).unwrap_or_default();
    if original.trim().is_empty() {
        original = toml::to_string(fallback).map_err(|error| error.to_string())?;
    }
    let text = replace_values(&original, values);
    std::fs::write(&path, text).map_err(|error| error.to_string())
}

fn replace_values(original: &str, values: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = original.lines().map(str::to_string).collect();

    for (key, value) in values {
        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        let position = lines.iter().position(|line| {
            line.trim_start()
                .strip_prefix(key)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        });
        match (position, value.is_empty()) {
            (Some(index), true) => {
                lines.remove(index);
            }
            (Some(index), false) => lines[index] = format!("{key} = \"{escaped}\""),
            (None, false) => lines.push(format!("{key} = \"{escaped}\"")),
            (None, true) => {}
        }
    }

    let mut text = lines.join("\n");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_values_keeps_comments_and_updates_keys() {
        let original = "# comment\nlastfm_api_key = \"old\"\nbind_addr = \"0.0.0.0:4533\"\n";
        let text = replace_values(
            original,
            &[("lastfm_api_key", "new\"key"), ("lastfm_api_secret", "s")],
        );
        assert_eq!(
            text,
            "# comment\nlastfm_api_key = \"new\\\"key\"\nbind_addr = \"0.0.0.0:4533\"\nlastfm_api_secret = \"s\"\n"
        );
    }

    #[test]
    fn replace_values_removes_empty_and_ignores_prefix_collisions() {
        let original = "lastfm_api_key_extra = 1\nlastfm_api_key=\"x\"\n";
        let text = replace_values(original, &[("lastfm_api_key", "")]);
        assert_eq!(text, "lastfm_api_key_extra = 1\n");
    }
}
