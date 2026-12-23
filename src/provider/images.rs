//! Local image variants. Only files requested by this snapshot are published.
use super::context::repository;
use crate::{
    ContentRepository, RussetConfig,
    paths::{ensure_no_symlink, ensure_relative},
};
use image::{ImageFormat, codecs::jpeg::JpegEncoder, imageops::FilterType};
use laravel::{
    prelude::*,
    view::minijinja::{self, State, Value, value::Kwargs},
};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

fn invalid(msg: impl ToString) -> minijinja::Error {
    minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, msg.to_string())
}

fn source(
    repo: &ContentRepository,
    entry: Option<Value>,
    path: &str,
) -> std::result::Result<PathBuf, minijinja::Error> {
    let config = laravel::config();
    let base = &config.app.base_path;
    let relative = Path::new(path.trim_start_matches('/'));
    ensure_relative(relative).map_err(invalid)?;
    if !path.starts_with('/') {
        let entry = entry.ok_or_else(|| {
            invalid("relative images need a page or entry=post; use / for public images")
        })?;
        let collection = entry.get_attr("collection")?;
        let slug = entry.get_attr("slug")?;
        return repo
            .find(
                collection
                    .as_str()
                    .ok_or_else(|| invalid("expected a content entry"))?,
                slug.as_str()
                    .ok_or_else(|| invalid("expected a content entry"))?,
            )
            .and_then(|entry| entry.asset(path))
            .map(PathBuf::from)
            .ok_or_else(|| {
                invalid(format!(
                    "missing bundle image {path} in {collection}:{slug}"
                ))
            });
    }
    for dir in &config.section::<RussetConfig>().assets {
        let file = dir.join(relative);
        ensure_no_symlink(base, &file).map_err(invalid)?;
        if base.join(&file).is_file() {
            return Ok(base.join(file));
        }
    }
    Err(invalid(format!("missing source image {path}")))
}

pub(super) fn resize(
    state: &State<'_, '_>,
    opts: Kwargs,
) -> std::result::Result<Value, minijinja::Error> {
    let path: String = opts.get("path")?;
    let entry = if opts.has("entry") {
        Some(opts.get::<Value>("entry")?)
    } else {
        state.lookup("page")
    };
    let width: u32 = opts.get("width")?;
    let height: Option<u32> = opts.get("height")?;
    let mode = opts
        .get::<Option<String>>("mode")?
        .unwrap_or_else(|| "fit".into());
    let format = opts
        .get::<Option<String>>("format")?
        .unwrap_or_else(|| "webp".into());
    let quality = opts.get::<Option<u8>>("quality")?;
    opts.assert_all_used()?;
    let repo = repository()?;
    variant(&repo, entry, &path, width, height, &mode, &format, quality).map(Value::from_serialize)
}

#[derive(serde::Serialize)]
struct Variant {
    url: String,
    width: u32,
    height: u32,
}

impl ContentRepository {
    /// Generate a proportional JPEG thumbnail for a public asset. The returned URL is
    /// application-relative. Apply the deployment prefix when rendering it in React.
    pub fn jpeg_thumbnail(&self, path: &str, width: u32) -> crate::Result<String> {
        let image = variant(self, None, path, width, None, "fit", "jpeg", None)
            .map_err(|e| crate::BuildError::content(Path::new(path), e.to_string()))?;
        Ok(image.url)
    }
}

#[allow(clippy::too_many_arguments)]
fn variant(
    repo: &ContentRepository,
    entry: Option<Value>,
    path: &str,
    width: u32,
    height: Option<u32>,
    mode: &str,
    format: &str,
    quality: Option<u8>,
) -> std::result::Result<Variant, minijinja::Error> {
    let codec = match format {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::WebP,
        _ => return Err(invalid("expected png, jpeg or webp")),
    };
    if quality.is_some_and(|q| codec != ImageFormat::Jpeg || !(1..=100).contains(&q)) {
        return Err(invalid("quality must be 1–100 and applies to JPEG only"));
    }
    if !(1..=8192).contains(&width)
        || height.is_some_and(|h| !(1..=8192).contains(&h))
        || !(mode == "fit" || mode == "crop" && height.is_some())
    {
        return Err(invalid(
            "expected dimensions 1–8192 and fit or crop with a height",
        ));
    }
    let input = source(repo, entry, path)?;
    let bytes = fs::read(&input).map_err(invalid)?;
    let mut digest = Sha256::new();
    digest.update(format!(
        "v1:{width}:{height:?}:{mode}:{format}:{quality:?}:"
    ));
    digest.update(&bytes);
    let mut name = String::new();
    for byte in &digest.finalize()[..16] {
        write!(name, "{byte:02x}").unwrap();
    }
    name.push('.');
    name.push_str(format);
    let cache = laravel::config().app.base_path.join("target/russet-images");
    let output = cache.join(&name);
    if !output.is_file() {
        fs::create_dir_all(&cache).map_err(invalid)?;
        let img = image::load_from_memory(&bytes).map_err(invalid)?;
        let filter = FilterType::Lanczos3;
        let resized = match (mode, height) {
            ("crop", Some(h)) => img.resize_to_fill(width, h, filter),
            (_, Some(h)) => img.resize(width, h, filter),
            _ => {
                let h =
                    (u64::from(img.height()) * u64::from(width)).div_ceil(u64::from(img.width()));
                if h > 8192 {
                    return Err(invalid("scaled height exceeds 8192"));
                }
                img.resize_exact(width, h as u32, filter)
            }
        };
        let mut file = tempfile::NamedTempFile::new_in(&cache).map_err(invalid)?;
        if codec == ImageFormat::Jpeg {
            JpegEncoder::new_with_quality(&mut file, quality.unwrap_or(85))
                .encode_image(&resized.to_rgb8())
                .map_err(invalid)?;
        } else {
            resized.write_to(&mut file, codec).map_err(invalid)?;
        }
        if let Err(e) = file.persist_noclobber(&output)
            && e.error.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(invalid(e));
        }
    }
    let (width, height) = image::image_dimensions(&output).map_err(invalid)?;
    let url = format!("/_russet/images/{name}");
    let _ = crate::revalidation::IMAGE_OWNER.try_with(|page| {
        repo.variants()
            .entry(page.clone())
            .or_default()
            .insert(name.clone());
    });
    repo.images().insert(name, output);
    Ok(Variant { url, width, height })
}

pub(super) async fn serve(
    Params(name): Params<String>,
    repo: Inject<ContentRepository>,
) -> laravel::Result<Response> {
    let file = repo
        .images()
        .get(&name)
        .cloned()
        .ok_or_else(|| laravel::abort(404))?;
    let bytes = tokio::fs::read(file).await?;
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            mime_guess::from_path(name)
                .first_or_octet_stream()
                .to_string(),
        )],
        bytes,
    )
        .into_response())
}
