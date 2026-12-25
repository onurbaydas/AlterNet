//! Small helpers: canonical CBOR encoding, private atomic files, time, randomness.

use crate::error::{AlterNetError, Result};
use serde::{Serialize, de::DeserializeOwned};
use std::io::Write;
use std::path::Path;

/// Encodes `value` as CBOR. Struct fields are written in declaration order,
/// so equal values always produce equal bytes; signatures rely on this.
pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    ciborium::into_writer(value, &mut buf).map_err(|e| AlterNetError::Encode(e.to_string()))?;
    Ok(buf)
}

/// Decodes CBOR and refuses trailing bytes, so a value has a single encoding length.
pub fn decode<T: DeserializeOwned>(mut data: &[u8]) -> Result<T> {
    let value =
        ciborium::from_reader(&mut data).map_err(|e| AlterNetError::Decode(e.to_string()))?;
    if !data.is_empty() {
        return Err(AlterNetError::Decode("trailing bytes".into()));
    }
    Ok(value)
}

/// UNIX time in seconds.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Fills an array from the operating system's random source. Panics if that
/// source fails: continuing with predictable bytes would be worse.
pub fn os_random<const N: usize>() -> [u8; N] {
    use rand::TryRng;
    let mut buf = [0u8; N];
    rand::rngs::SysRng
        .try_fill_bytes(&mut buf)
        .expect("operating system random source failed");
    buf
}

/// Uniform random number in `0..bound` (`0` when `bound` is `0`).
pub fn random_below(bound: u64) -> u64 {
    if bound == 0 {
        return 0;
    }
    use rand::RngExt;
    rand::rng().random_range(0..bound)
}

/// Creates `dir` (and its parents) readable only by the current user.
pub fn create_private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes `data` so that readers see either the old or the new file, never a
/// partial one. The file is only readable by the current user.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AlterNetError::InvalidInput("path has no parent directory".into()))?;
    std::fs::create_dir_all(parent)?;
    let suffix = data_encoding::HEXLOWER.encode(&os_random::<8>());
    let tmp = parent.join(format!(".tmp-{suffix}"));
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        file.write_all(data)?;
        file.sync_data()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(result?)
}

/// Loads a CBOR state file; a missing file yields the default value.
pub fn load_state<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match std::fs::read(path) {
        Ok(bytes) => decode(&bytes)
            .map_err(|e| AlterNetError::Decode(format!("{} is damaged: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn save_state<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    write_atomic(path, &encode(value)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_bytes_are_rejected() {
        let mut bytes = encode(&7u32).unwrap();
        assert_eq!(decode::<u32>(&bytes).unwrap(), 7);
        bytes.push(0);
        assert!(decode::<u32>(&bytes).is_err());
    }

    #[test]
    fn atomic_write_replaces_and_is_private() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/state");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn damaged_state_is_an_error_not_an_empty_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state");
        assert_eq!(load_state::<Vec<u32>>(&path).unwrap(), Vec::<u32>::new());
        std::fs::write(&path, b"\xff\xff").unwrap();
        assert!(load_state::<Vec<u32>>(&path).is_err());
    }
}
