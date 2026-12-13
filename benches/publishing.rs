//! Run via python3 benches/run.py. Generate input outside the measured interval.
use laravel::Application;
use russet::{
    BuildOptions, BuildService, ContentRepository, Feed, MarkdownCollection, RouteProvider,
    RussetConfig, RussetServiceProvider,
};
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
        fs::write(dir.join(file), format!("---\ntitle: Post {i}\nauthor: Example\ndate: 2025-01-01\ntags: [tag-{}]\ncategories: [category-{}]\n---\n## Intro\n\n[Docs](/docs/section-0/post-0/#intro) [More](#intro) [Blog](https://example.com/blog/)\n\n```rust\nlet x = {i};\n```\n{image}",i%100,i%10)).unwrap();
    }
    let ns = Arc::new(AtomicU64::default());
    let timer = ns.clone();
    let app = Application::configure()
        .for_testing(root)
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
    let report = rt
        .block_on(BuildService.build(&app, &BuildOptions::default()))
        .unwrap();
    let mut files = 0;
    let mut bytes = 0;
    for f in walkdir::WalkDir::new(&report.output) {
        let f = f.unwrap();
        if f.file_type().is_file() {
            files += 1;
            bytes += f.metadata().unwrap().len();
        }
    }
    let lookup = ns.load(Ordering::Relaxed) as f64 / 1e6;
    let mut result = serde_json::json!({"concurrency":workers,"delay_ms":wait,"data_items":data,"images":images,"entries":n,"files":files,"bytes":bytes,"lookup_ms":lookup,"build_ms":report.elapsed.as_secs_f64()*1000.-lookup});
    if let Some(times) = serde_json::to_value(&report).unwrap().get("timings") {
        for (key, value) in times.as_object().unwrap() {
            result[format!("{key}_ms")] = serde_json::json!(
                value["secs"].as_f64().unwrap() * 1000. + value["nanos"].as_f64().unwrap() / 1e6
            );
        }
    }
    println!("{result}");
}
