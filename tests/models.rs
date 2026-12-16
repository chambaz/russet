mod support;

use russet::MarkdownCollection;
use std::{collections::BTreeMap, fs, path::Path};
use support::*;

#[derive(serde::Deserialize)]
struct Examples {
    headings: Vec<String>,
    listings: Vec<Listing>,
}

#[derive(serde::Deserialize)]
struct Listing {
    size: usize,
    pages: Vec<Vec<String>>,
    files: BTreeMap<String, String>,
}

fn examples() -> Examples {
    serde_json::from_str(include_str!("fixtures/models.json")).unwrap()
}

#[tokio::test]
async fn lean_heading_ids_match_the_rendered_table_of_contents() {
    let temp = tempfile::tempdir().unwrap();
    write_files(
        temp.path(),
        &[
            (
                "resources/views/post.html",
                "{% for h in page.toc %}{{ h.id }} {% endfor %}",
            ),
            (
                "content/blog/post.md",
                "---\ntitle: Post\n---\n## Intro\n## Intro-1\n## Intro\n## Intro\n## !!!\n## ???\n## Later {.note #intro-2}\n",
            ),
        ],
    );
    let app = app_builder(temp.path(), |c| {
        c.collection(MarkdownCollection::new("blog").template("post"));
    })
    .create();
    let output = build(&app).await.unwrap().output;
    let mut expected = examples().headings;
    expected.push("intro-2".into());
    let html = read(&output, "blog/post/index.html");
    assert_eq!(html.split_whitespace().collect::<Vec<_>>(), expected);
}

fn snapshot(root: &Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .map(Result::unwrap)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| {
            let path = entry.path();
            (
                path.strip_prefix(root).unwrap().to_owned(),
                fs::read(path).unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn lean_pages_and_files_match_serial_and_concurrent_builds() {
    let mut used_parallel_writer = false;
    for Listing { size, pages, files } in examples().listings {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_files(
            root,
            &[
                ("resources/views/post.html", "{{ page.slug }}"),
                (
                    "resources/views/list.html",
                    "{% for post in posts %}{{ post.slug }} {% endfor %}",
                ),
            ],
        );
        fs::create_dir_all(root.join("content/blog")).unwrap();
        for i in 0..files.len() {
            write_post(root, &format!("post-{}.md", 100 + i), "title: Post");
        }
        let app = |workers| {
            app_builder(root, move |c| {
                c.render_concurrency(workers).collection(
                    MarkdownCollection::new("blog")
                        .template("post")
                        .index("/blog/", "list")
                        .paginate(size),
                );
            })
            .create()
        };
        let serial = snapshot(&build(&app(1)).await.unwrap().output);
        let report = build(&app(4)).await.unwrap();
        if report.page_writer.workers > 0 {
            assert_eq!(report.page_writer.mode, russet::PageWriterMode::Parallel);
            used_parallel_writer = true;
        }
        let out = &report.output;
        for (path, body) in &files {
            assert_eq!(&read(out, path), body, "{path}");
        }
        for (i, expected) in pages.iter().enumerate() {
            let path = if i == 0 {
                "blog/index.html".into()
            } else {
                format!("blog/page/{}/index.html", i + 1)
            };
            let html = read(out, &path);
            assert_eq!(
                &html.split_whitespace().collect::<Vec<_>>(),
                expected,
                "{path}"
            );
        }
        assert!(out.join("blog/page/1/index.html").exists());
        assert!(!out.join(format!("blog/page/{}", pages.len() + 1)).exists());
        assert_eq!(serial, snapshot(out));
    }
    assert!(
        used_parallel_writer,
        "no fixture exercised background writes"
    );
}
