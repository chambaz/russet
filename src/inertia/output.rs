use super::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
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
        let path = Path::new(ROOT)
            .join(&target.output_path)
            .with_extension("json");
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
            let file = fs::File::open(staging.join(path)).map_err(|e| BuildError::file(path, e))?;
            let mut hash = Sha256::new();
            let mut reader = std::io::BufReader::new(file);
            loop {
                use std::io::BufRead;
                let bytes = reader.fill_buf()?;
                if bytes.is_empty() {
                    break;
                }
                hash.update(bytes);
                let n = bytes.len();
                reader.consume(n);
            }
            if hash.finalize().as_slice() != expected {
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
