import assert from 'node:assert/strict'
import { test } from 'node:test'
import { readFileSync } from 'node:fs'
import { HttpCancelledError } from '@inertiajs/core'
import { published, staticClient, staticOptions } from 'russet-inertia'

test('only exported pages activate the transport', () => {
  assert.deepEqual(staticOptions(), {})
  assert.equal(staticClient(), undefined)
  globalThis.document = { querySelector: () => null }
  assert.deepEqual(staticOptions(), {})
  assert.equal(staticClient(), undefined)
})

test('public visits use static files and preserve browser state', async () => {
  const base = '/docs/'
  const initial = { url: base, version: 'v1', component: 'Page', props: { russet: { base, version: 1 } } }
  globalThis.window = globalThis
  globalThis.document = { querySelector: () => ({ textContent: JSON.stringify(initial) }) }
  globalThis.location = new URL('https://example.org/docs/?q=a%20b&q=c#intro')
  assert.equal(staticOptions().page.url, '/docs/?q=a%20b&q=c')
  globalThis.location = new URL('https://example.org/docs/')
  const client = staticClient()
  const headers = { 'X-Inertia': 'true', Authorization: 'unused' }
  const visit = { method: 'get', url: '/docs/', headers }
  const vectors = new URL('../../src/inertia/urls.json', import.meta.url)
  for (const [route, file, canonical] of JSON.parse(readFileSync(vectors, 'utf8'))) {
    const url = published(base, route)
    let request
    globalThis.fetch = async (path, options) => {
      request = { path, options }
      return Response.json({ ...initial, url: published(base, canonical) })
    }
    const result = await client.request({ ...visit, url: url + '?q=rust#intro' })
    assert.equal(request.path, `/docs/_russet/inertia/${file}.json`)
    assert.equal(request.options.credentials, 'omit')
    assert.equal(request.options.headers, undefined)
    assert.equal(result.headers['x-inertia'], 'true')
    assert.equal(JSON.parse(result.data).url, published(base, canonical) + '?q=rust')
  }
  let fetched = false
  globalThis.fetch = async () => { fetched = true }
  for (const url of ['/docs2/?q=rust#intro', 'https://elsewhere.org/docs/', 'http://example.org/docs/']) {
    const result = await client.request({ ...visit, url })
    assert.equal(result.status, 409)
    assert.equal(result.headers['x-inertia-location'], new URL(url, location).href)
    await assert.rejects(client.request({ ...visit, url, signal: AbortSignal.abort() }), HttpCancelledError)
  }
  assert.equal(fetched, false)
  for (const invalid of [{ method: 'post' }, { url: 'mailto:hello@example.org' }, { url: 'https://[' },
    { url: '/docs/a%2fb' }, { url: '/docs//file' }, { url: '/docs/%xy' },
    { headers: { ...headers, 'x-inertia-partial-component': 'Page' } }]) {
    await assert.rejects(client.request({ ...visit, ...invalid }))
  }
  const controller = new AbortController()
  globalThis.fetch = (_, { signal }) => new Promise((_, reject) => {
    signal.addEventListener('abort', () => reject(signal.reason), { once: true })
  })
  const interrupted = client.request({ ...visit, signal: controller.signal })
  controller.abort()
  await assert.rejects(interrupted, HttpCancelledError)
  for (const response of [() => new Response('', { status: 404 }), () => new Response('<html>'),
    () => new Response('{', { headers: { 'Content-Type': 'application/json' } }),
    () => Response.json({ ...initial, url: '/docs/', version: 'v2' }), () => Response.json({})]) {
    globalThis.fetch = async () => response()
    const fallback = await client.request(visit)
    assert.equal(fallback.status, 409)
    assert.equal(fallback.headers['x-inertia-location'], location.href)
    await assert.rejects(client.request({ ...visit, signal: AbortSignal.abort() }), HttpCancelledError)
    const prefetch = { ...visit, headers: { ...headers, Purpose: 'prefetch' } }
    assert.deepEqual(await client.request(prefetch), fallback)
    await assert.rejects(client.request({ ...prefetch, signal: AbortSignal.abort() }), HttpCancelledError)
  }
})

test('initialization, visits and failed prefetches preserve the requested query across mounts', async () => {
  const headers = { 'X-Inertia': 'true' }
  for (const base of ['/', '/docs/', '/docs/v2/']) {
    const initial = { url: base, version: 'v1', component: 'Article', props: { russet: { base, version: 1 } } }
    globalThis.window = globalThis
    globalThis.document = { querySelector: () => ({ textContent: JSON.stringify(initial) }) }
    for (const query of ['', '?q=', '?q=a%20b&q=c', '?sort=+&q=%23%3F', '?x=é']) {
      globalThis.location = new URL('https://example.org' + base + query + '#start')
      const { page, http } = staticOptions()
      assert.equal(page.url, base + location.search)
      for (const route of ['page', 'nested/child/', 'été', 'manual.html']) {
        const url = new URL(base + route + query + '#target', location)
        const visit = { method: 'get', url: url.href, headers }
        const canonical = url.pathname + (route.endsWith('/') || route.endsWith('.html') ? '' : '/')
        globalThis.fetch = async () => Response.json({ ...initial, url: canonical })
        const result = await http.request(visit)
        assert.equal(JSON.parse(result.data).url, canonical + url.search)
        for (const path of [url.href, 'https://other.org' + url.pathname + url.search + url.hash]) {
          globalThis.fetch = async () => new Response('', { status: 404 })
          const fallback = await http.request({ ...visit, url: path })
          assert.equal(fallback.status, 409)
          assert.equal(fallback.headers['x-inertia-location'], path)
          assert.deepEqual(await http.request({ ...visit, url: path, headers: { ...headers, Purpose: 'prefetch' } }), fallback)
        }
      }
    }
  }
})
