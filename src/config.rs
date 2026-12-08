//! 설정 파일 (`ssh_rune.toml`): 화면 설정, 접속할 호스트, 실행할 스크립트, 자주 쓰는 명령 목록.
//! 스크립트 파일은 설정 파일 옆의 `scripts/` 디렉터리에 둔다.

use std::path::{Path, PathBuf};

use serde::Deserialize;

pub const FILE_NAME: &str = "ssh_rune.toml";
/// 설정 파일 경로를 직접 지정하는 환경 변수
pub const ENV: &str = "SSH_RUNE_CONFIG";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub ui: Ui,
    #[serde(default)]
    pub defaults: Defaults,
    #[serde(default)]
    pub hosts: Vec<Host>,
    #[serde(default)]
    pub scripts: Vec<Script>,
    #[serde(default)]
    pub commands: Vec<Command>,
}

/// 화면 설정.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    #[serde(default)]
    pub theme: Theme,
}

/// 색 테마. system 은 운영체제 설정을 따른다.
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// 호스트에 값이 없을 때 쓰는 기본값.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    pub user: Option<String>,
    pub identity: Option<String>,
    /// 연결 제한 시간(초)
    pub timeout: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    /// 목록에 보이는 이름 (설정 안에서 겹치면 안 된다)
    pub name: String,
    /// 주소 또는 ~/.ssh/config 별칭
    pub host: String,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub identity: Option<String>,
    #[serde(default)]
    pub description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// 목록에 보이는 이름 (설정 안에서 겹치면 안 된다)
    pub label: String,
    /// `scripts/` 안의 파일 이름
    pub file: String,
    #[serde(default)]
    pub description: String,
}

/// 자주 쓰는 명령: 결과 옆 목록에서 제목을 누르면 명령 입력칸에 채워진다.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    /// 목록에 보이는 제목 (설정 안에서 겹치면 안 된다)
    pub title: String,
    /// 입력칸에 채울 명령
    pub command: String,
}

pub const DEFAULT_TIMEOUT: u64 = 10;

impl Config {
    pub fn host(&self, name: &str) -> Option<&Host> {
        self.hosts.iter().find(|h| h.name == name)
    }

    pub fn script(&self, label: &str) -> Option<&Script> {
        self.scripts.iter().find(|s| s.label == label)
    }

    pub fn user_for(&self, host: &Host) -> String {
        host.user.clone().or_else(|| self.defaults.user.clone()).unwrap_or_default()
    }

    pub fn identity_for(&self, host: &Host) -> Option<String> {
        host.identity.clone().or_else(|| self.defaults.identity.clone())
    }

    pub fn timeout(&self) -> u64 {
        self.defaults.timeout.unwrap_or(DEFAULT_TIMEOUT)
    }
}

impl Host {
    /// "user@host:port" (계정/포트는 있을 때만)
    pub fn address(&self, user: &str) -> String {
        let mut s = if user.is_empty() { self.host.clone() } else { format!("{user}@{}", self.host) };
        if let Some(p) = self.port {
            s += &format!(":{p}");
        }
        s
    }
}

/// 설정 파일 찾기: 환경 변수 SSH_RUNE_CONFIG, 현재 디렉터리, 실행 파일 디렉터리와 그 상위 디렉터리 순.
pub fn find() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os(ENV) {
        return Ok(PathBuf::from(p));
    }
    let cwd = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok();
    let dirs = cwd.iter().map(PathBuf::as_path).chain(exe.iter().flat_map(|e| e.ancestors().skip(1)));
    for dir in dirs {
        let p = dir.join(FILE_NAME);
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(format!("config file {FILE_NAME} not found (current directory, next to the executable, or env {ENV})"))
}

pub fn load(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let cfg: Config = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    for (i, h) in cfg.hosts.iter().enumerate() {
        if h.name.trim().is_empty() || h.host.trim().is_empty() {
            return Err(format!("{}: hosts[{i}] needs a non-empty name and host", path.display()));
        }
        if cfg.hosts[..i].iter().any(|o| o.name == h.name) {
            return Err(format!("{}: duplicate host name '{}'", path.display(), h.name));
        }
    }
    for (i, s) in cfg.scripts.iter().enumerate() {
        if s.label.trim().is_empty() || s.file.trim().is_empty() {
            return Err(format!("{}: scripts[{i}] needs a non-empty label and file", path.display()));
        }
        if cfg.scripts[..i].iter().any(|o| o.label == s.label) {
            return Err(format!("{}: duplicate script label '{}'", path.display(), s.label));
        }
    }
    for (i, c) in cfg.commands.iter().enumerate() {
        if c.title.trim().is_empty() || c.command.trim().is_empty() {
            return Err(format!("{}: commands[{i}] needs a non-empty title and command", path.display()));
        }
        if cfg.commands[..i].iter().any(|o| o.title == c.title) {
            return Err(format!("{}: duplicate command title '{}'", path.display(), c.title));
        }
    }
    Ok(cfg)
}

/// 설정 파일 옆의 scripts 디렉터리
pub fn scripts_dir(config_path: &Path) -> PathBuf {
    config_path.parent().unwrap_or(Path::new(".")).join("scripts")
}
