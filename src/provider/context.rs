use crate::{ContentRepository, site::SiteUrl};
use laravel::{
    http::{Next, Request, Response, middleware},
    view::{
        minijinja::{self, Value, value::Kwargs},
        share,
    },
};
use serde_json::json;

tokio::task_local! {
 pub(super) static REQUEST:ContentRepository;
}

pub(super) fn current(kind: &str, path: &str, title: &str, description: Option<&str>) {
    let app = &laravel::config().app;
    let url = SiteUrl::parse(&app.url)
        .map(|s| s.absolute(path))
        .unwrap_or_else(|_| path.into());
    super::seo::update(kind, title, description.unwrap_or_default(), &url);
    share(
        "current",
        json!({"kind":kind,"path":path,"url":url,"title":title,"description":description.unwrap_or_default()}),
    );
}

#[middleware]
pub(super) async fn layout(request: Request, next: Next) -> laravel::Result<Response> {
    if request.path() == crate::dev::VERSION_PATH {
        return Ok(next.run(request).await);
    }
    let content = laravel::resolve::<ContentRepository>().await?;
    share("data", content.data());
    share("site", super::templates::site_data(&content));
    Ok(super::seo::META
        .scope(
            Default::default(),
            REQUEST.scope((*content).clone(), async move {
                let path = request.path();
                current(
                    if path == "/404.html" {
                        "error"
                    } else {
                        "route"
                    },
                    path,
                    &laravel::config().app.name,
                    None,
                );
                next.run(request).await
            }),
        )
        .await)
}

pub(super) fn query(
    f: impl FnOnce(&ContentRepository) -> Value,
) -> Result<Value, minijinja::Error> {
    REQUEST.try_with(f).map_err(|_| {
        minijinja::Error::new(
            minijinja::ErrorKind::InvalidOperation,
            "content requires a request",
        )
    })
}
pub(super) fn register(env: &mut minijinja::Environment<'_>) {
    env.add_global("seo", Value::from_object(super::seo::Tags));
    env.add_function("asset_url", super::assets::asset_url);
    env.add_function("entries", |name: &str, options: Kwargs| {
        let limit: Option<usize> = options.get("limit")?;
        options.assert_all_used()?;
        query(|repo| {
            Value::from_serialize(
                repo.iter_collection(name)
                    .take(limit.unwrap_or(usize::MAX))
                    .collect::<Vec<_>>(),
            )
        })
    });
    env.add_function("entry", |name: &str, slug: &str| {
        query(|repo| Value::from_serialize(repo.find(name, slug)))
    });
    env.add_function("tagged", |name: &str, tag: &str| {
        query(|repo| Value::from_serialize(repo.tagged(name, tag)))
    });
    env.add_function("terms", |name: &str, taxonomy: &str| {
        query(|repo| Value::from_serialize(repo.terms(name, taxonomy)))
    });
    for key in ["section", "get_section"] {
        env.add_function(key, |name: &str| {
            query(|repo| Value::from_serialize(repo.section(name)))
        });
    }
}
