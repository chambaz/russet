---
title: Four example applications
label: Explore the examples
description: Choose a site, try a visitor journey and follow the code that implements it.
---

Use the [showcase](/showcase/) to open the live demos. For local experiments, install Rust 1.99 or later, Git, Node 24 and npm 11.10 or later. Each directory is a separate Laravel Rust application.

```sh
git clone https://github.com/chambaz/russet-examples.git
cd russet-examples/sidereal
cp .env.example .env
npm ci
export APP_URL=http://127.0.0.1:8080
npm run export
cargo run --release --locked -- russet:serve --port 8080
```

## Sidereal: catalog pages

Open `/atlas/`, select Orion, then Rigel. Select **Compare star** and visit Betelgeuse. The comparison stays on screen. Inspect `_site/stars/24436/index.html` and `_site/_russet/inertia/stars/24436/index.json`.

Read [the catalog](https://github.com/chambaz/russet-examples/blob/main/sidereal/src/catalog.rs) for the route and search providers, then [the React layout](https://github.com/chambaz/russet-examples/blob/main/sidereal/resources/js/app.tsx) for the comparison state. Recreate the [small catalog](/docs/catalog/) first.

## Dayline: interactive timetables

Open [a train journey](https://dayline.russet.site/trains/1220/?to=701#s723) and refresh it. The boarding and exit stops stay selected. The timetable comes from the export. The [React component](https://github.com/chambaz/russet-examples/blob/main/dayline/resources/js/app.tsx) reads the query and fragment to highlight the journey. See [static navigation](/docs/inertia-navigation/).

## Monochrome: mixed rendering

Open [an ordinary record](https://monochrome.russet.site/archive/259681/) and follow **More by Carleton E. Watkins**. A normal link opens an Inertia archive with a search term. See [the collection settings](https://github.com/chambaz/russet-examples/blob/main/monochrome/src/lib.rs) and [mixed pages](/docs/inertia-pages/). For a local build, run `python3 scripts/archive.py` from `monochrome/` before exporting.

## Mise: public recipes and private data

Open [Mise](https://mise.russet.site/), find pesto and change the serving count. Follow the kitchen link. The boundary between static pages and the live service is in [the route definitions](https://github.com/chambaz/russet-examples/blob/main/mise/src/lib.rs). The [public export](/docs/hybrid/) works alone. Follow the [Mise setup](https://github.com/chambaz/russet-examples/tree/main/mise) for PostgreSQL and the live kitchen.
