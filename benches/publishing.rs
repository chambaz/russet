//! Run via python3 benches/run.py. Generate input outside the measured interval.
use laravel::Application;
use russet::{
    BuildOptions, BuildService, ContentRepository, Feed, MarkdownCollection, RouteProvider,
    RussetConfig, RussetServiceProvider,
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    hint::black_box,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(serde::Deserialize, serde::Serialize)]
struct Metadata {
    author: String,
}

struct Lookup(Arc<AtomicU64>);
#[async_trait::async_trait]
impl RouteProvider for Lookup {
    async fn paths(&self, app: &Application) -> russet::Result<Vec<String>> {
        let repo = app.resolve::<ContentRepository>().await;
        let keys = repo
            .all()
            .iter()
            .map(|e| (&e.collection, &e.slug))
            .collect::<Vec<_>>();
        let start = Instant::now();
        for (name, slug) in keys {
            black_box(repo.find(name, slug).unwrap());
        }
        self.0
            .store(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
        Ok(vec![])
    }
}

fn main() {
    let Ok(size) = std::env::var("RUSSET_BENCH_SIZE") else {
        return;
    };
    let n = size.parse::<usize>().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let variable = |key| {
        std::env::var(key)
            .ok()
            .map(|v| v.parse::<usize>().unwrap())
            .unwrap_or_default()
    };
    let workers = variable("RUSSET_WORKERS").max(1);
    let wait = variable("RUSSET_DELAY_MS") as u64;
    let data = variable("RUSSET_DATA");
    let headings = variable("RUSSET_HEADINGS");
    let images = variable("RUSSET_IMAGES");
    if data > 0 {
        fs::create_dir(root.join("data")).unwrap();
        fs::write(
            root.join("data/items.json"),
            serde_json::to_vec(&(0..data).collect::<Vec<_>>()).unwrap(),
        )
        .unwrap();
    }
    if images > 0 {
        fs::create_dir(root.join("public")).unwrap();
        for i in 0..images {
            fs::write(
                root.join(format!("public/{i}.svg")),
                format!("<svg><!--{i}--></svg>"),
            )
            .unwrap();
        }
    }
    for i in 0..n {
        let docs = i % 2 == 0;
        let folder = if docs {
            format!("docs/section-{}", i % 20)
        } else {
            "blog".into()
        };
        let dir = root.join("content").join(folder);
        let bundle = i % 50 == 1;
        let dir = if bundle {
            dir.join(format!("post-{i}"))
        } else {
            dir
        };
        fs::create_dir_all(&dir).unwrap();
        let (file, image) = if bundle {
            fs::write(dir.join("image.svg"), "<svg/>").unwrap();
            ("index.md".to_string(), "![Image](image.svg)")
        } else {
            (format!("post-{i}.md"), "")
        };
        let extra = if i == 0 {
            "\n## Intro\n".repeat(headings)
        } else {
            String::new()
        };
        fs::write(dir.join(file), format!("---\ntitle: Post {i}\nauthor: Example\ndate: 2025-01-01\ntags: [tag-{}]\ncategories: [category-{}]\n---\n## Intro\n\n[Docs](/docs/section-0/post-0/#intro) [More](#intro) [Blog](https://example.com/blog/)\n\n```rust\nlet x = {i};\n```\n{image}{extra}",i%100,i%10)).unwrap();
    }
    let ns = Arc::new(AtomicU64::default());
    let timer = ns.clone();
    let mut builder = Application::configure().for_testing(root);
    if std::env::var_os("RUSSET_PRODUCTION").is_some() {
        builder = builder.with_env("APP_DEBUG", "false");
    }
    let app = builder
        .with_env("APP_URL", "https://example.com/guide")
        .with_providers(|p| {
            p.add(RussetServiceProvider);
        })
        .with_config(move |c, _| {
            if wait > 0 {
                c.section_mut::<RussetConfig>()
                    .routes_from("/delayed/{slug}", (0..100).map(|i| i.to_string()));
            }
            c.section_mut::<RussetConfig>()
                .render_concurrency(workers)
                .fail_on_broken_links(true)
                .route_provider(Lookup(timer))
                .collection(
                    MarkdownCollection::new("docs")
                        .front_matter::<Metadata>()
                        .permalink("/docs/{path}/"),
                )
                .collection(
                    MarkdownCollection::new("blog")
                        .front_matter::<Metadata>()
                        .index("/blog/", "russet::collection")
                        .paginate(20)
                        .taxonomy("tags")
                        .taxonomy("categories")
                        .feed("/rss.xml")
                        .feed(Feed::atom("/atom.xml")),
                );
        })
        .with_routing(move |r, _| {
            r.routes(move |r| {
                r.get("/delayed/{slug}", move || async move {
                    tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                    laravel::view::Html::raw("<p>OK</p>")
                });
            });
        })
        .create();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mode = std::env::var("RUSSET_MODE").unwrap_or_else(|_| "fresh".to_owned());
    match mode.as_str() {
        "fresh" => {}
        "rebuild" | "edit" => {
            rt.block_on(BuildService.build(&app, &BuildOptions::default()))
                .unwrap();
            if mode == "edit" {
                let post = root.join("content/blog/post-1/index.md");
                let body = fs::read_to_string(&post).unwrap();
                fs::write(post, format!("{body}\nOne edit.\n")).unwrap();
            }
        }
        _ => panic!("expected fresh, rebuild or edit"),
    }
    let start = Instant::now();
    let report = rt
        .block_on(BuildService.build(&app, &BuildOptions::default()))
        .unwrap();
    // Include return-time drops, including removal of the old site on replacement.
    let elapsed = start.elapsed();
    let mut digest = std::env::var_os("RUSSET_VERIFY").map(|_| Sha256::new());
    let mut files = 0;
    let mut bytes = 0;
    let tree = walkdir::WalkDir::new(&report.output);
    let tree = if digest.is_some() {
        tree.sort_by_file_name()
    } else {
        tree
    };
    for entry in tree {
        let entry = entry.unwrap();
        if entry.file_type().is_file() {
            files += 1;
            bytes += entry.metadata().unwrap().len();
            if let Some(hash) = &mut digest {
                let path = entry.path().strip_prefix(&report.output).unwrap();
                hash.update(path.to_str().unwrap());
                hash.update([0]);
                hash.update(Sha256::digest(fs::read(entry.path()).unwrap()));
            }
        }
    }
    let lookup = ns.load(Ordering::Relaxed) as f64 / 1e6;
    let mut result = serde_json::json!({"headings":headings,"concurrency":workers,"delay_ms":wait,"data_items":data,"images":images,"entries":n,"files":files,"bytes":bytes,"lookup_ms":lookup,"build_ms":report.elapsed.as_secs_f64()*1000.-lookup});
    result["debug"] = u8::from(app.config().app.debug).into();
    result["wall_ms"] = (elapsed.as_secs_f64() * 1000.).into();
    if let Some(hash) = digest {
        let diagnostics =
            serde_json::to_vec(&(&report.broken_links, &report.seo_warnings)).unwrap();
        result["diagnostics_sha256"] = Sha256::digest(diagnostics).as_slice().into();
        result["output_sha256"] = hash.finalize().as_slice().into();
    }
    if let Some(times) = serde_json::to_value(&report).unwrap().get("timings") {
        for (key, value) in times.as_object().unwrap() {
            result[format!("{key}_ms")] = serde_json::json!(
                value["secs"].as_f64().unwrap() * 1000. + value["nanos"].as_f64().unwrap() / 1e6
            );
        }
    }
    if std::env::var_os("RUSSET_REPLAY").is_some() {
        // Optimistic controls. No planning, checking, parsing, routing or output swap.
        let inputs = files_under(&root.join("content"));
        let start = Instant::now();
        for file in &inputs {
            black_box(fs::read(file).unwrap());
        }
        result["read_ms"] = (start.elapsed().as_secs_f64() * 1000.).into();
        let buffers: Vec<_> = files_under(&report.output)
            .into_iter()
            .map(|file| {
                (
                    file.strip_prefix(&report.output).unwrap().to_owned(),
                    fs::read(file).unwrap(),
                )
            })
            .collect();
        let copy = tempfile::tempdir_in(root).unwrap();
        let start = Instant::now();
        for (path, bytes) in &buffers {
            let path = copy.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        result["replay_ms"] = (start.elapsed().as_secs_f64() * 1000.).into();
    }
    println!("{result}");
}

fn files_under(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    walkdir::WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .map(Result::unwrap)
        .filter(|file| file.file_type().is_file())
        .map(|file| file.into_path())
        .collect()
}
