# Selective revalidation — architecture RFC (experimental)

**Status:** investigation branch; the cache primitive in `src/revalidation.rs` is
not a complete incremental static regeneration implementation.

## User story

A public database-backed Laravel Rust route was prerendered yesterday. When
one product changes, its published HTML and its optional Inertia navigation
JSON should refresh without rebuilding unrelated pages. Readers should never
receive a newly generated HTML document with an older JSON payload.

## Existing Russet guarantees to preserve

- Explicit export selection and a shared content snapshot.
- Strict validation and output-collision prevention before publishing.
- Link and SEO checks and `BeforePublish` build tasks.
- A complete staging directory replaces the old managed export on success.
- Inertia HTML and navigation JSON are validated as a matched snapshot.
- Failed builds leave the previous complete export unchanged.

These guarantees are currently built around a **whole-site** staging
transaction. Updating individual files is not simply an optimization of
`BuildService::build`; it requires a second publication model.

## Research and tradeoffs

- [Next.js ISR](https://nextjs.org/docs/app/guides/incremental-static-regeneration)
  supports time-based and on-demand regeneration, including stale responses.
  Its docs warn that multi-instance filesystem caches need a shared handler.
- [Vercel's ISR architecture](https://vercel.com/docs/incremental-static-regeneration)
  publishes consistent HTML and data payloads and supports rolling back
  deployment-specific generations.
- Russet has no runtime server requirement for a static deployment. It cannot
  promise regeneration on a plain static host without supplying a live
  regeneration service or a CI/deployment integration.

## Proposed public API (NOT IMPLEMENTED)

```rust
config.section_mut::<RussetConfig>()
    .revalidate("/products/{slug}", Revalidate::on_demand()
        .tag("products")
        .ttl(Duration::from_secs(3600)));
```

An explicit route policy names public, reproducible routes; it must never
implicitly enable every GET route. Authenticated or user-specific page data
must be prohibited at the export boundary.

## Proposed publication lifecycle

1. **Select:** validate an exact canonical path against the last published
   manifest. Confirm it was published and opted into revalidation.
2. **Snapshot:** resolve a fresh, stable public data snapshot. Determine the
   target and its dependencies; either rerender dependents or reject an update
   that leaves the sitemap, index or feed inconsistent.
3. **Render:** run the same Laravel handler, middleware and Inertia capture
   rules as the initial build, with the same deployment URL and asset version.
4. **Validate:** check the new HTML, assets, outgoing links, metadata and
   optional JSON against the rest of the current published site. Never skip
   security checks or overwrite the prior generation on an error.
5. **Publish:** atomically switch a manifest/pointer to a versioned generation
   containing the HTML and JSON together. Do **not** rename two unrelated
   files sequentially and call that transaction atomic.
6. **Invalidate:** purge CDN/host caches for all affected paths together.
   Coordinate generation and invalidation across app instances.
7. **Recover:** retain last-known-good bytes, surface errors, implement
   bounded retries and support deployment rollback.

## Primitive implemented in this branch

`RevalidationCache::get_or_render` is an in-process, single-flight cache
for a public response snapshot. It caches HTML and optional JSON **as one
Arc value**, supports TTL and explicit async invalidation, isolates routes,
and retains the previous value after a failed regeneration without serving
it implicitly. It can support a live cached route today.

The cache is not deployed static output; it has no persistent storage or
shared invalidation and the lock map grows with distinct keys. Keep keys
bounded and never use the primitive for tenant-specific, private, or
authenticated content.

## Critical correctness tests for a complete implementation

- Concurrent invalidation while rendering never reintroduces an obsolete
  generation; requests across two processes do not race.
- Invalid/slash-encoded paths cannot escape the managed output root.
- Renders fail on broken links, SEO inconsistencies, redirect loops and
  HTML/JSON mismatches; prior output remains functional.
- An entry rename regenerates dependent listing pages, feeds, sitemap,
  taxonomy, search and aliases; deletion cannot strand stale links.
- Prefix deployments and two hosts with different APP_URL values do not mix.
- Deploy rollback restores old HTML, JSON and the asset-version pointer
  together; mixed asset generations cause full document reload.
- Invalidation is authenticated and authorized; private responses are never
  cached; cache policy is explicit and observable.
- Crash recovery between generation write and pointer switch is deterministic.
- Traffic spikes, long renders and high-cardinality paths cannot exhaust
  memory, disk, tasks, or global locks.

## Suggested development phases

1. Keep this prototype private until cache API tests are green.
2. Add a stable build dependency graph and read-only `russet impact` report.
3. Implement exact-path eager regeneration with versioned snapshots on a
   single Caddy/Laravel host.
4. Add durable shared storage and host adapters, followed by TTL/on-demand
   and multi-instance tests.
5. Only then consider stale-while-revalidate and tag invalidation.

**Do not describe the present branch as production ISR.** It is the smallest
safe concurrency primitive and an architecture proposal for further work.
