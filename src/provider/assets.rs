use super::context::REQUEST;
use crate::{
    RussetConfig,
    paths::{encode_segment, ensure_no_symlink, ensure_relative},
};
use laravel::view::minijinja::{Error, ErrorKind, value::Kwargs};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) fn asset_url(name: &str, kwargs: Kwargs) -> Result<String, Error> {
    let fingerprint: Option<bool> = kwargs.get("fingerprint")?;
    kwargs.assert_all_used()?;
    let name = name.strip_prefix('/').unwrap_or(name);
    let relative = Path::new(name);
    let error = |msg: String| Error::new(ErrorKind::InvalidOperation, msg);
    ensure_relative(relative).map_err(|e| error(e.to_string()))?;
    let mut url = format!(
        "/{}",
        name.split('/')
            .map(encode_segment)
            .collect::<Vec<_>>()
            .join("/")
    );
    if fingerprint.unwrap_or(false) {
        let config = laravel::config();
        let file = config
            .section::<RussetConfig>()
            .assets
            .iter()
            .map(|dir| dir.join(relative))
            .find(|p| config.app.base_path.join(p).is_file())
            .ok_or_else(|| error(format!("missing asset {name}")))?;
        ensure_no_symlink(&config.app.base_path, &file).map_err(|e| error(e.to_string()))?;
        let path = config.app.base_path.join(file);
        let hash = REQUEST
            .try_with(|repo| {
                repo.asset_hash(&path, || {
                    let mut file = std::fs::File::open(&path)?;
                    let mut hasher = Sha256::new();
                    use std::{fmt::Write, io::Read};
                    let mut block = [0; 16384];
                    loop {
                        let n = file.read(&mut block)?;
                        if n == 0 {
                            break;
                        }
                        hasher.update(&block[..n]);
                    }
                    let mut hex = String::new();
                    for byte in &hasher.finalize()[..10] {
                        write!(hex, "{byte:02x}").unwrap();
                    }
                    Ok(hex)
                })
            })
            .map_err(|_| error("asset_url requires a request".into()))?
            .map_err(|e| error(e.to_string()))?;
        url.push_str("?v=");
        url.push_str(&hash);
    }
    Ok(url)
}
