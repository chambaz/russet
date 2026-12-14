use super::seo::{META, Page, PageKind};
use super::{LiveContent, SNAPSHOT};
use crate::{ContentRepository, RussetConfig, site::SiteUrl};
use laravel::{
    http::{Next, Request, Response, middleware},
    view::{
        minijinja::{
            self, Value,
            value::{Enumerator, Kwargs, Object},
        },
        share,
    },
};
use std::{cell::OnceCell, sync::Arc};

tokio::task_local! {
    static REQUEST: (laravel::container::Inject<LiveContent>, OnceCell<ContentRepository>);
}

pub(super) fn snapshot() -> Option<ContentRepository> {
    SNAPSHOT.try_with(Clone::clone).ok().or_else(|| {
        REQUEST
            .try_with(|(_, cached)| cached.get().cloned())
            .ok()
            .flatten()
    })
}

pub(super) fn remember(repo: ContentRepository) -> ContentRepository {
    REQUEST
        .try_with(|(_, cached)| cached.get_or_init(|| repo.clone()).clone())
        .unwrap_or(repo)
}

// MiniJinja callbacks are synchronous. Reuse the injected or build snapshot if
// present; otherwise defer discovery until the template actually asks for it.
pub(super) fn repository() -> Result<ContentRepository, minijinja::Error> {
    if let Some(repo) = snapshot() {
        return Ok(repo);
    }
    REQUEST
        .try_with(|(live, _)| {
            let config = laravel::config();
            live.get(
                &config.app.base_path,
                config.section::<RussetConfig>(),
                config.app.debug,
            )
            .map(remember)
            .map_err(|e| {
                minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, e.to_string())
            })
        })
        .map_err(|_| {
            minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                "content requires a request",
            )
        })?
}

#[derive(Debug)]
enum Shared {
    Data,
    Site,
}

impl Shared {
    fn value(&self) -> Result<Value, minijinja::Error> {
        let repo = repository()?;
        Ok(match self {
            Self::Data => repo.template_data().clone(),
            Self::Site => Value::from_serialize(super::templates::site_data(&repo)),
        })
    }
}

impl Object for Shared {
    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        match self.value().and_then(|value| value.get_item(key)) {
            Ok(value) if value.is_undefined() => None,
            Ok(value) => Some(value),
            Err(error) => Some(error.into()),
        }
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        match self.value().and_then(|v| Ok(v.try_iter()?.collect())) {
            Ok(keys) => Enumerator::Values(keys),
            Err(error) => Enumerator::Values(vec![error.into()]),
        }
    }
}

pub(super) fn current(
    kind: PageKind,
    path: &str,
    title: &str,
    description: Option<&str>,
    collection: Option<&str>,
    page_number: Option<usize>,
) {
    let app = &laravel::config().app;
    let url = SiteUrl::parse(&app.url)
        .map(|s| s.application_url(path))
        .unwrap_or_else(|_| path.into());
    let page = Page {
        kind,
        collection: collection.map(str::to_owned),
        page_number,
        path: path.into(),
        url,
        title: title.into(),
        description: description.unwrap_or_default().into(),
    };
    share("current", &page);
    META.with(|slot| slot.replace(page));
}

#[middleware]
pub(super) async fn layout(request: Request, next: Next) -> laravel::Result<Response> {
    if request.path() == crate::dev::VERSION_PATH {
        return Ok(next.run(request).await);
    }
    let live = laravel::resolve::<LiveContent>().await?;
    Ok(META
        .scope(
            Default::default(),
            REQUEST.scope((live, OnceCell::new()), async move {
                let path = request.path();
                current(
                    if path == "/404.html" {
                        PageKind::Error
                    } else {
                        PageKind::Route
                    },
                    path,
                    &laravel::config().app.name,
                    None,
                    None,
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
    Ok(f(&repository()?))
}
pub(super) fn register(env: &mut minijinja::Environment<'_>) {
    env.add_global("data", Value::from_object(Shared::Data));
    env.add_global("site", Value::from_object(Shared::Site));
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
