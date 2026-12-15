use super::*;
use crate::ExportSource;
use serde_json::json;

#[test]
fn selective_views_compose_but_fixed_renderers_replace_each_other() {
    use crate::{MarkdownCollection, RussetConfig};
    for (view, component) in [
        ("record", "Plate"),
        ("entry", "Article"),
        ("Article", "article"),
    ] {
        let blog = || MarkdownCollection::new("blog");
        for collection in [
            blog().template(view).inertia_template(component),
            blog().inertia_template(component).template(view),
        ] {
            assert_eq!(collection.template, view);
            assert_eq!(collection.entry_component.as_deref(), Some(component));
            assert!(collection.selected_entries_only);
        }
        assert!(!blog().inertia("Post").template(view).uses_inertia());
        let mut config = RussetConfig::default();
        config
            .inertia(true)
            .collection(blog().inertia_template(view).template(view));
        assert!(
            config
                .validate()
                .unwrap_err()
                .to_string()
                .contains("different names")
        );
    }
}

#[test]
fn browser_navigation_files_match_exported_paths() {
    let vectors: Vec<[String; 3]> = serde_json::from_str(include_str!("urls.json")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut pages = Pages::default();
    for [_, file, canonical] in vectors {
        let target = ExportTarget::new(&canonical, ExportSource::Route).unwrap();
        assert_eq!(target.canonical_path, canonical);
        pages
            .write(dir.path(), &target, "", b"{}", String::new())
            .unwrap();
        let path = percent_encoding::percent_decode_str(&file)
            .decode_utf8()
            .unwrap();
        assert!(
            dir.path()
                .join(format!("_russet/inertia/{path}.json"))
                .is_file()
        );
    }
}

fn fixture() -> (Visit, PageObject) {
    let visit = Visit {
        url: "/demo/demo/".into(),
        base: "/demo/".into(),
        page: RefCell::default(),
    };
    let mut page = PageObject {
        component: "Article".into(),
        url: visit.url.clone(),
        ..Default::default()
    };
    page.props
        .insert("russet".into(), json!({"base":visit.base, "version":1}));
    (visit, page)
}

#[test]
fn reject_session_and_incremental_data_without_logging_values() {
    let (visit, mut page) = fixture();
    validate(&page, &visit).unwrap();
    page.props
        .insert("errors".into(), json!({"email":"private"}));
    let error = validate(&page, &visit).unwrap_err();
    assert!(error.contains("errors") && !error.contains("private"));
    page.props.remove("errors");
    page.metadata.merge_props.push("posts".into());
    assert!(validate(&page, &visit).unwrap_err().contains("mergeProps"));
    page.metadata.merge_props.clear();
    page.encrypt_history = true;
    assert!(validate(&page, &visit).is_err());
    page.encrypt_history = false;
    page.url = "/demo/".into();
    assert!(validate(&page, &visit).is_err());
}

#[test]
fn require_matching_capture_bootstrap_and_ssr_root() {
    let (_, mut page) = fixture();
    page.props.insert("stars".into(), json!([{"mag": 1.0}]));
    let html = format!(
        r#"<head></head><script type="application/json" data-page="app">{}</script><div data-server-rendered="true" id="app"></div>"#,
        json!(page)
    );
    let html = html.replace("\"mag\":1.0", "\"mag\":1");
    assert!(document::ordinary(&html).is_err());
    assert!(document::ordinary("<head></head><p>Normal</p>").is_ok());
    let (output, _) = document::prepare(&html, &page, 4096).unwrap();
    assert!(output.contains("russet-static"));
    for broken in [
        html.replace("Article", "Other"),
        html.replace("true", "false"),
        html.repeat(2),
        output,
    ] {
        assert!(document::prepare(&broken, &page, 4096).is_err());
    }
    assert!(document::prepare(&html, &page, html.len()).is_err());
}

#[test]
fn reject_version_drift_and_task_changes_to_either_file() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut pages = Pages::default();
    let target = ExportTarget::new("/guide.html", ExportSource::Route).unwrap();
    crate::publish::write_new(root, &target.output_path, b"html").unwrap();
    pages
        .write(root, &target, "html", b"{}", "one".into())
        .unwrap();
    pages.verify(root).unwrap();
    let other = ExportTarget::new("/", ExportSource::Route).unwrap();
    assert!(
        pages
            .write(root, &other, "html", b"{}", "two".into())
            .is_err()
    );
    for name in ["guide.html", "_russet/inertia/guide.json"] {
        let path = root.join(name);
        let original = std::fs::read(&path).unwrap();
        std::fs::write(&path, "edited").unwrap();
        assert!(pages.verify(root).is_err());
        std::fs::write(path, original).unwrap();
    }
    std::fs::write(root.join("_russet/inertia/extra.json"), "{}").unwrap();
    assert!(pages.verify(root).is_err());
}
