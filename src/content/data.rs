use crate::{BuildError, Result};
use serde_json::{Map, Value};
use std::{fs, path::Path};

pub(super) fn load(dir: &Path) -> Result<Value> {
    if !dir.try_exists().map_err(|e| BuildError::file(dir, e))? {
        return Ok(Value::Object(Map::new()));
    }
    directory(dir)
}

fn directory(dir: &Path) -> Result<Value> {
    if dir.is_symlink() {
        return Err(BuildError::Symlink(dir.into()));
    }
    let mut values = Map::new();
    let mut files = fs::read_dir(dir)
        .and_then(|items| items.collect::<std::io::Result<Vec<_>>>())
        .map_err(|e| BuildError::file(dir, e))?;
    files.sort_by_key(|e| e.file_name());
    for file in files {
        let path = file.path();
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("."))
        {
            continue;
        }
        if path.is_symlink() {
            return Err(BuildError::Symlink(path));
        }
        let (key, value) = if path.is_dir() {
            (path.file_name(), directory(&path)?)
        } else {
            let Some(ext @ ("yaml" | "yml" | "toml" | "json")) =
                path.extension().and_then(|s| s.to_str())
            else {
                continue;
            };
            if !path.is_file() {
                continue;
            }
            let raw = fs::read_to_string(&path).map_err(|e| BuildError::file(&path, e))?;
            let value = match ext {
                "toml" => toml::from_str(&raw).map_err(|e| BuildError::content(&path, e))?,
                "json" => serde_json::from_str(&raw).map_err(|e| BuildError::content(&path, e))?,
                _ => serde_saphyr::from_str_with_options(
                    &raw,
                    serde_saphyr::options! {strict_booleans:true},
                )
                .map_err(|e| BuildError::content(&path, e))?,
            };
            (path.file_stem(), value)
        };
        let key = key
            .and_then(|s| s.to_str())
            .ok_or_else(|| BuildError::content(&path, "invalid data key"))?;
        if values.insert(key.into(), value).is_some() {
            return Err(BuildError::content(
                &path,
                format!("duplicate data key {key}"),
            ));
        }
    }
    Ok(Value::Object(values))
}
