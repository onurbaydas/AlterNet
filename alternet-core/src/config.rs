//! Configuration: built-in defaults, then `config.toml`, then `ALTERNET_*`
//! environment variables, then whatever the program overrides itself.

use crate::error::{AlterNetError, Result};
use crate::onion::{MAX_HOPS, MIN_HOPS};
use libp2p::Multiaddr;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Name of the configuration file inside the data directory.
pub const FILE_NAME: &str = "config.toml";

const GIB: u64 = 1 << 30;

/// How much is done to hide who requests what.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Privacy {
    /// Connections are encrypted and padded, nothing else.
    Clear,
    /// Adds random delays and cover traffic.
    #[default]
    Padded,
    /// Lookups and downloads go through several relays, so neither the relays
    /// nor the provider learn both your address and what you read.
    Onion,
    /// All connections go through Tor; direct connections are impossible.
    Tor,
}

impl std::str::FromStr for Privacy {
    type Err = AlterNetError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "clear" => Ok(Self::Clear),
            "padded" => Ok(Self::Padded),
            "onion" => Ok(Self::Onion),
            "tor" => Ok(Self::Tor),
            other => Err(AlterNetError::Config(format!(
                "unknown privacy level `{other}` (use clear, padded, onion or tor)"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Where the identity, blocks and lists are stored.
    pub data_dir: PathBuf,
    /// Port for TCP and QUIC (UDP). 0 picks a free one.
    pub port: u16,
    /// Storage limit such as `"20GB"`. Empty: 5 % of the free space, between 1 and 50 GiB.
    pub quota: String,
    /// Nodes contacted first, as `/ip4/…/tcp/…/p2p/…`.
    pub bootstrap: Vec<String>,
    /// Addresses under which this node is reachable from outside.
    pub external_addresses: Vec<String>,
    /// Find other nodes on the local network.
    pub mdns: bool,
    /// Ask the router to forward the port.
    pub upnp: bool,
    /// Relay connections and onion packets for others. Unset: only
    /// `alternet-node` does.
    pub relay: Option<bool>,
    /// Answer DHT queries. Unset: decided from how reachable this node is.
    pub dht_server: Option<bool>,
    pub privacy: Privacy,
    /// Relays per onion route.
    pub onion_hops: usize,
    /// SOCKS5 address of a running Tor daemon. Empty: use the embedded client.
    pub tor_proxy: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir(),
            port: 0,
            quota: String::new(),
            bootstrap: Vec::new(),
            external_addresses: Vec::new(),
            mdns: true,
            upnp: true,
            relay: None,
            dht_server: None,
            privacy: Privacy::Padded,
            onion_hops: 2,
            tor_proxy: String::new(),
        }
    }
}

impl Config {
    /// Defaults for `data_dir`, without reading any file.
    pub fn with_data_dir(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            ..Self::default()
        }
    }

    /// Loads `file`, or `<data_dir>/config.toml` when it exists, and applies
    /// the environment. An explicit `data_dir` wins over both.
    pub fn load(file: Option<&Path>, data_dir: Option<&Path>) -> Result<Self> {
        Self::load_with_env(file, data_dir, |name| std::env::var(name).ok())
    }

    fn load_with_env(
        file: Option<&Path>,
        data_dir: Option<&Path>,
        env: impl Fn(&str) -> Option<String>,
    ) -> Result<Self> {
        let env = |name: &str| env(name).filter(|v| !v.trim().is_empty());
        let base = data_dir
            .map(Path::to_path_buf)
            .or_else(|| env("ALTERNET_DATA_DIR").map(PathBuf::from));
        let implicit = base
            .clone()
            .unwrap_or_else(default_data_dir)
            .join(FILE_NAME);
        let mut config = match file {
            Some(file) => Self::from_file(file)?,
            None if implicit.exists() => Self::from_file(&implicit)?,
            None => Self::default(),
        };
        if let Some(base) = base {
            config.data_dir = base;
        } else if file.is_none() && !implicit.exists() {
            config.data_dir = default_data_dir();
        }
        config.apply_env(env)?;
        config.validate()?;
        Ok(config)
    }

    fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| AlterNetError::Config(format!("{}: {e}", path.display())))?;
        toml::from_str(&text).map_err(|e| AlterNetError::Config(format!("{}: {e}", path.display())))
    }

    fn apply_env(&mut self, env: impl Fn(&str) -> Option<String>) -> Result<()> {
        let list = |v: String| {
            v.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
        };
        let boolean = |name: &str, v: String| match v.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" => Ok(false),
            _ => Err(AlterNetError::Config(format!(
                "{name} must be true or false"
            ))),
        };
        if let Some(v) = env("ALTERNET_PORT") {
            self.port = v
                .trim()
                .parse()
                .map_err(|_| AlterNetError::Config("ALTERNET_PORT is not a port".into()))?;
        }
        if let Some(v) = env("ALTERNET_QUOTA") {
            self.quota = v;
        }
        if let Some(v) = env("ALTERNET_BOOTSTRAP") {
            self.bootstrap = list(v);
        }
        if let Some(v) = env("ALTERNET_EXTERNAL_ADDRESSES") {
            self.external_addresses = list(v);
        }
        if let Some(v) = env("ALTERNET_PRIVACY") {
            self.privacy = v.parse()?;
        }
        if let Some(v) = env("ALTERNET_TOR_PROXY") {
            self.tor_proxy = v;
        }
        for (name, field) in [
            ("ALTERNET_MDNS", &mut self.mdns),
            ("ALTERNET_UPNP", &mut self.upnp),
        ] {
            if let Some(v) = env(name) {
                *field = boolean(name, v)?;
            }
        }
        if let Some(v) = env("ALTERNET_RELAY") {
            self.relay = Some(boolean("ALTERNET_RELAY", v)?);
        }
        if let Some(v) = env("ALTERNET_DHT_SERVER") {
            self.dht_server = Some(boolean("ALTERNET_DHT_SERVER", v)?);
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        if !self.quota.trim().is_empty() {
            parse_size(&self.quota)?;
        }
        if !(MIN_HOPS..=MAX_HOPS).contains(&self.onion_hops) {
            return Err(AlterNetError::Config(format!(
                "onion_hops must be between {MIN_HOPS} and {MAX_HOPS}"
            )));
        }
        self.bootstrap_addrs()?;
        self.external_addrs()?;
        Ok(())
    }

    pub fn bootstrap_addrs(&self) -> Result<Vec<Multiaddr>> {
        parse_addrs(&self.bootstrap)
    }

    pub fn external_addrs(&self) -> Result<Vec<Multiaddr>> {
        parse_addrs(&self.external_addresses)
    }

    /// Storage limit in bytes.
    pub fn quota_bytes(&self) -> Result<u64> {
        if self.quota.trim().is_empty() {
            Ok((free_space(&self.data_dir).unwrap_or(20 * GIB) / 20).clamp(GIB, 50 * GIB))
        } else {
            parse_size(&self.quota)
        }
    }

    pub fn identity_path(&self) -> PathBuf {
        self.data_dir.join("identity.key")
    }
}

fn parse_addrs(addrs: &[String]) -> Result<Vec<Multiaddr>> {
    addrs
        .iter()
        .map(|a| {
            a.parse()
                .map_err(|e| AlterNetError::Config(format!("invalid address `{a}`: {e}")))
        })
        .collect()
}

/// Parses sizes such as `500MB`, `20 GB`, `1.5GiB` or plain bytes. Units are binary.
pub fn parse_size(text: &str) -> Result<u64> {
    let invalid = || AlterNetError::Config(format!("invalid size `{text}` (example: 20GB)"));
    let text_trimmed = text.trim();
    let split = text_trimmed
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(text_trimmed.len());
    let (number, unit) = text_trimmed.split_at(split);
    let number: f64 = number.parse().map_err(|_| invalid())?;
    let factor = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return Err(invalid()),
    };
    let bytes = number * factor;
    if !bytes.is_finite() || bytes < 1.0 || bytes > (1u64 << 50) as f64 {
        return Err(invalid());
    }
    Ok(bytes as u64)
}

/// `~/.alternet`, or `%USERPROFILE%\.alternet` on Windows.
pub fn default_data_dir() -> PathBuf {
    std::env::home_dir()
        .filter(|h| !h.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".alternet")
}

fn free_space(dir: &Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    // The directory may not exist yet; its closest existing parent decides.
    let dir = dir.ancestors().find_map(|p| p.canonicalize().ok())?;
    (&disks)
        .into_iter()
        .filter(|d| dir.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_size("1024").unwrap(), 1024);
        assert_eq!(parse_size("20GB").unwrap(), 20 * GIB);
        assert_eq!(parse_size(" 1.5 GiB ").unwrap(), GIB + GIB / 2);
        for bad in ["", "GB", "0", "-1GB", "1XB", "99999999TB", "1.2.3"] {
            assert!(parse_size(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn file_then_environment() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.toml"),
            "port = 4001\nprivacy = \"onion\"\nmdns = false\n",
        )
        .unwrap();
        let env = |name: &str| match name {
            "ALTERNET_PORT" => Some("5000".to_string()),
            "ALTERNET_RELAY" => Some("yes".to_string()),
            _ => None,
        };
        let config = Config::load_with_env(None, Some(dir.path()), env).unwrap();
        assert_eq!(config.port, 5000);
        assert_eq!(config.privacy, Privacy::Onion);
        assert!(config.relay == Some(true) && !config.mdns);
        assert_eq!(config.data_dir, dir.path());
    }

    #[test]
    fn mistakes_are_reported_not_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("c.toml");
        for text in [
            "privcy = \"tor\"",
            "privacy = \"tro\"",
            "bootstrap = [\"nonsense\"]",
            "onion_hops = 1",
            "quota = \"lots\"",
        ] {
            std::fs::write(&file, text).unwrap();
            assert!(
                Config::load_with_env(Some(&file), None, |_| None).is_err(),
                "{text}"
            );
        }
        assert!(Config::load_with_env(Some(&dir.path().join("none")), None, |_| None).is_err());
    }
}
