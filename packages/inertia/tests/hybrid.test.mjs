import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'

// The adapter is dependency-free apart from Inertia core. Replace that import
// with a deterministic test double to exercise routing without a browser.
const source = (await readFile(new URL('../index.js', import.meta.url), 'utf8'))
  .replace(
    "import { getInitialPageFromDOM, HttpCancelledError, http } from '@inertiajs/core'",
    `const getInitialPageFromDOM = () => globalThis.__page
const HttpCancelledError = class extends Error {}
const http = { getClient: () => globalThis.__live }`,
  )
const { hybridOptions } = await import('data:text/javascript,' + encodeURIComponent(source))

function setup({ staticPage = true, base = '/' } = {}) {
  globalThis.__page = {
    url: base,
    version: 'assets-1',
    component: 'Home',
    props: { russet: { base, version: 1 } },
  }
  globalThis.location = {
    origin: 'https://example.org',
    href: 'https://example.org' + base,
    search: '',
  }
  const calls = []
  globalThis.__live = {
    request(config) {
      calls.push(config)
      return Promise.resolve({ status: 200, data: '{"component":"Live"}', headers: { 'x-inertia': 'true' } })
    },
  }
  globalThis.document = {
    querySelector(query) {
      return query.includes('russet-static') && staticPage ? {} : null
    },
  }
  globalThis.fetch = async (url, options) => {
    calls.push({ staticUrl: url, options })
    return {
      status: 200,
      headers: new Headers({ 'content-type': 'application/json' }),
      async json() {
        return {
          url: base + 'about/',
          version: 'assets-1',
          component: 'About',
          props: { russet: { base, version: 1 } },
        }
      },
    }
  }
  return calls
}

test('static visit stays credential-free and serves Inertia JSON', async () => {
  const calls = setup({ base: '/demo/' })
  const client = hybridOptions({ base: '/demo/', livePaths: ['/account/'] }).http
  const response = await client.request({
    method: 'get',
    url: 'https://example.org/demo/about/',
    headers: { 'x-inertia': 'true' },
  })
  assert.equal(response.status, 200)
  assert.equal(calls.length, 1)
  assert.equal(calls[0].staticUrl, '/demo/_russet/inertia/about/index.json')
  assert.equal(calls[0].options.credentials, 'omit')
})

test('live visits and form writes use original Inertia transport', async () => {
  const calls = setup()
  const client = hybridOptions({ base: '/', livePaths: ['/account'] }).http
  for (const method of ['get', 'post']) {
    const config = { method, url: 'https://example.org/account/settings', headers: {} }
    const response = await client.request(config)
    assert.equal(response.status, 200)
  }
  assert.equal(calls.length, 2)
  assert(calls.every((call) => !call.staticUrl))
})

test('a live initial Inertia document can transition to a static page', async () => {
  const calls = setup({ staticPage: false })
  const client = hybridOptions({ livePaths: ['/account'] }).http
  const response = await client.request({
    method: 'get', url: 'https://example.org/about/', headers: { 'x-inertia': 'true' },
  })
  assert.equal(response.status, 200)
  assert.equal(calls[0].staticUrl, '/_russet/inertia/about/index.json')
})

test('the live route prefix does not capture a similarly named static route', async () => {
  const calls = setup()
  const client = hybridOptions({ livePaths: ['/account'] }).http
  await client.request({
    method: 'get', url: 'https://example.org/accounting/', headers: { 'x-inertia': 'true' },
  })
  assert(calls[0].staticUrl)
})

test('external and outside-mount URLs stay document visits', async () => {
  setup({ base: '/demo/' })
  const client = hybridOptions({ base: '/demo/', livePaths: ['/account'] }).http
  for (const url of ['https://evil.example/account', 'https://example.org/account/']) {
    const response = await client.request({ method: 'get', url, headers: {} })
    assert.equal(response.status, 409)
    assert.equal(response.headers['x-inertia-location'], url)
  }
})

test('misconfigured live paths and site mounts fail early', () => {
  setup()
  for (const livePaths of [['//evil.example'], ['/account?secret=1'], ['/foo/../bar']]) {
    assert.throws(() => hybridOptions({ livePaths }), /Expected an absolute application path/)
  }
  assert.throws(() => hybridOptions({ base: '/demo' }), /slash-terminated/)
})
