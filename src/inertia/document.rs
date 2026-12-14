use laravel::inertia::PageObject;
use lol_html::{RewriteStrSettings, element, html_content::ContentType, rewrite_str, text};
use serde_json::Value;

const BOOTSTRAP: &str = "script[data-page]";

pub(super) fn ordinary(html: &str) -> Result<(), String> {
    let mut found = false;
    rewrite_str(
        html,
        RewriteStrSettings::new().append_element_content_handler(element!(BOOTSTRAP, |_| {
            found = true;
            Ok(())
        })),
    )
    .map_err(|e| e.to_string())?;
    if found {
        return Err("missing capture: call russet::inertia::capture in root_view".into());
    }
    Ok(())
}

pub(super) fn prepare(
    html: &str,
    page: &PageObject,
    limit: usize,
) -> Result<(String, Vec<u8>), String> {
    let mut heads = 0;
    let mut scripts = Vec::new();
    let mut roots = Vec::new();
    let mut embedded = String::new();
    let mut marker = false;
    let output = rewrite_str(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("head", |el| {
                heads += 1;
                el.prepend(
                    r#"<meta name="russet-static" content="1">"#,
                    ContentType::Html,
                );
                Ok(())
            }))
            .append_element_content_handler(element!("meta[name=russet-static]", |_| {
                marker = true;
                Ok(())
            }))
            .append_element_content_handler(element!(BOOTSTRAP, |el| {
                scripts.push((el.get_attribute("data-page"), el.get_attribute("type")));
                Ok(())
            }))
            .append_element_content_handler(text!(BOOTSTRAP, |chunk| {
                embedded.push_str(chunk.as_str());
                Ok(())
            }))
            .append_element_content_handler(element!("[data-server-rendered=true]", |el| {
                roots.push(el.get_attribute("id"));
                Ok(())
            })),
    )
    .map_err(|e| e.to_string())?;
    let error = |reason: &str| format!("{}: {reason}", page.component);
    if heads != 1 || marker {
        return Err(error(
            "expected one head without a pre-existing russet-static marker",
        ));
    }
    if !matches!((&scripts[..], &roots[..]), ([(Some(id), Some(kind))], [Some(root)])
        if !id.is_empty() && id == root && kind == "application/json")
    {
        return Err(error(
            "expected one Inertia bootstrap script and matching SSR root",
        ));
    }
    let json = serde_json::to_vec(page).map_err(|_| error("cannot serialize page"))?;
    if json.len() > limit || output.len() > limit {
        return Err(error("page exceeds max_body"));
    }
    let parsed =
        serde_json::from_str::<Value>(&embedded).map_err(|_| error("invalid bootstrap JSON"))?;
    if serde_json::from_slice::<Value>(&json).ok().as_ref() != Some(&parsed) {
        return Err(error("bootstrap does not match the captured page"));
    }
    Ok((output, json))
}
