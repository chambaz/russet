use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(crate) const ROOT: &str = "_russet/inertia";

#[derive(Default)]
pub(crate) struct Pages {
    version: Option<String>,
    files: HashMap<PathBuf, [u8; 32]>,
    pub(crate) bytes: usize,
}

impl Pages {
    fn path(target: &ExportTarget) -> PathBuf {
        Path::new(ROOT)
            .join(&target.output_path)
            .with_extension("json")
    }

    pub(crate) fn version(&self) -> Option<String> {
        self.version.clone()
    }

    pub(crate) fn digests(&self, target: &ExportTarget) -> Option<([u8; 32], [u8; 32])> {
        Some((
            *self.files.get(&target.output_path)?,
            *self.files.get(&Self::path(target))?,
        ))
    }

    // Reuse without loading a potentially damaged navigation file into memory.
    pub(crate) fn copy(
        &mut self,
        output: &Path,
        staging: &Path,
        target: &ExportTarget,
        version: &str,
    ) -> Result<()> {
        let json = Self::path(target);
        crate::publish::copy_new(staging, &json, &output.join(&json))?;
        self.version.get_or_insert_with(|| version.to_owned());
        self.bytes += staging.join(&json).metadata()?.len() as usize;
        for path in [target.output_path.clone(), json] {
            let digest = crate::publish::digest(&staging.join(&path))?;
            self.files.insert(path, digest);
        }
        Ok(())
    }

    pub(crate) fn count(&self) -> usize {
        self.files.len() / 2
    }

    pub(crate) fn write(
        &mut self,
        staging: &Path,
        target: &ExportTarget,
        html: &str,
        json: &[u8],
        version: String,
    ) -> Result<()> {
        if self.version.as_ref().is_some_and(|v| v != &version) {
            return Err(BuildError::Publish(format!(
                "{}: Inertia asset version changed during rendering",
                target.canonical_path
            )));
        }
        self.version = Some(version);
        let path = Self::path(target);
        crate::publish::write_new(staging, &path, json)?;
        self.bytes += json.len();
        self.files.insert(path, Sha256::digest(json).into());
        self.files
            .insert(target.output_path.clone(), Sha256::digest(html).into());
        Ok(())
    }

    // Tasks may transform other output but must leave hydrated pages and props intact.
    pub(crate) fn verify(&self, staging: &Path) -> Result<()> {
        for (path, expected) in &self.files {
            if &crate::publish::digest(&staging.join(path))? != expected {
                return Err(BuildError::content(
                    path,
                    "a task changed a static Inertia file",
                ));
            }
        }
        for entry in walkdir::WalkDir::new(staging) {
            let entry = entry.map_err(|e| BuildError::Publish(e.to_string()))?;
            let path = entry
                .path()
                .strip_prefix(staging)
                .expect("walk starts at staging");
            if entry.file_type().is_file()
                && Path::new(&path.as_os_str().to_ascii_lowercase()).starts_with(ROOT)
                && !self.files.contains_key(path)
            {
                return Err(BuildError::content(
                    path,
                    "reserved for Inertia navigation data",
                ));
            }
        }
        Ok(())
    }
}
