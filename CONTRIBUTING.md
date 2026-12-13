# Contributing

Open an issue for a bug or proposed change. Include your Rust, Laravel Rust and Russet versions, the smallest example that shows the problem, and the expected and actual output. For security issues, follow [SECURITY.md](SECURITY.md).

Branch from `main` and submit a pull request against `main`. Keep each change focused, explain why it is needed, and update the docs if behavior changes. All required checks must pass and review threads must be resolved before merge. Contributions use the [MIT license](LICENSE).

Use Rust 1.99 or newer. Run formatting, Clippy and the workspace test suite before submitting a change. Include a test for new route, content or publishing behavior. Prefer public Laravel Rust APIs over private framework internals. Keep the package route-first and avoid introducing required external services. Never publish release artifacts without maintainer approval.

## Checking a change

From the repository root, run the following checks with the lockfile in place.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p russet --locked --no-default-features
cargo doc --locked --no-deps
cargo +1.99.0 check --locked --workspace --all-targets
```

## Verifying the published files

Use Python 3.11 or later, Node 24 and a clean checkout. In each application,
copy `.env.example` to `.env` if the latter does not exist. Build the stylesheet
with `npm ci` and `npm run css` in `site/`. These checks replace both
applications' generated output and use a temporary consumer application.

```sh
python3 scripts/verify_sites.py
cargo package --locked
python3 scripts/verify_package.py
```

The website check compares complete inventories, verifies repeat builds,
parses XML and exercises prefix and draft deployments. The package check
compiles the tutorial and the route provider from the documentation.
For timing and memory comparisons, see [publishing benchmarks](benches/README.md).

## Publishing a release (maintainers)

The first upload (`0.1.0-rc.1`) uses `cargo publish --locked -p russet` locally.
After that upload, add a [trusted publisher](https://crates.io/docs/trusted-publishing)
in the crate settings: GitHub repository `chambaz/russet`, workflow `publish.yml`,
environment `crates-io`. No repository secret is needed.

For each subsequent release, update the version, lockfile, install instructions
and changelog in a PR. After CI passes and the PR merges, publish a GitHub
release from `main` with the exact tag `v` followed by the Cargo version.
For example, use `v0.1.0-rc.2` and select **Set as a pre-release** for that
candidate. Publishing the GitHub release starts the upload. Pushing a tag
or saving a draft does not.
