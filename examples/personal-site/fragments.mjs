import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const base = process.argv[2]
const url = base + 'reading/'
const list = base + 'account/list'
const fallback = 'Your saved posts are unavailable.'
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
try {
  const plain = await browser.newPage({ javaScriptEnabled: false })
  const requests = []
  plain.on('request', r => requests.push(r.url()))
  await plain.goto(url)
  await plain.getByText(fallback).waitFor()
  assert.equal(await plain.locator('[aria-busy]').count(), 0)
  assert(!requests.includes(list))
  await plain.getByText('Browse all posts').click()
  assert.equal(plain.url(), base + 'blog/')

  const page = await browser.newPage()
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.goto(base + 'account/save')
  const loaded = page.waitForResponse(list)
  await page.getByText('Save Field notes').click()
  const response = await loaded
  assert.equal(response.headers()['cache-control'], 'private, no-store')
  assert(await response.request().headerValue('cookie'))
  await page.getByText('Saved: Field notes').waitFor()
  assert.equal(page.url(), url)
  await page.context().clearCookies()
  await page.reload()
  const failed = page.locator('[data-russet-fragment-error]')
  await failed.waitFor()
  assert.equal(await failed.innerText(), fallback)
  assert.equal(await failed.getAttribute('aria-busy'), null)

  const headers = { 'content-type': 'text/html', 'x-russet-fragment': '1' }
  const retry = () => page.evaluate(async () => {
    const { mountFragments } = await import('../fragments.js')
    await mountFragments().finished
  })
  for (const result of [
    { status: 302, headers: { location: base + 'account/save' } },
    { status: 503, headers, body: 'Unavailable' },
    { contentType: 'text/html', body: 'Entire login page' },
    { headers: { ...headers, 'content-type': 'text/html-invalid' }, body: 'Invalid' },
    { headers, body: 'é'.repeat(131073) },
  ]) {
    await page.route(list, route => route.fulfill(result), { times: 1 })
    await retry()
    assert.equal(await failed.innerText(), fallback)
  }
  await page.evaluate(async () => {
    const { mountFragments } = await import('../fragments.js')
    const el = document.querySelector('[data-russet-fragment]')
    for (const base of ['/a%2fb/', '/a%5cb/', '/%2e./', '/./', '/%ff/', '/bad%/']) {
      let rejected = false
      try { mountFragments(document, { base }) } catch (error) { rejected = error.message === 'Invalid fragment mount' }
      if (!rejected) throw new Error(`Accepted unsafe base: ${base}`)
    }
    window.calls = []
    window.fetch = (url, options) => {
      window.calls.push({ url: url.href, cache: options.cache })
      return new Promise(resolve => { window.resolve = resolve })
    }
    for (const path of ['//example.org', '/a//b', '/a/.', '/..', '/a/%2f', '/a\\b', '/a\nb', '/a?b']) {
      el.dataset.russetFragment = path
      await mountFragments().finished
    }
    el.dataset.russetFragment = '/account/list'
    const first = mountFragments()
    const stale = window.resolve
    await mountFragments().finished
    first.abort()
    const second = mountFragments()
    const reply = text => new Response(text, { headers: { 'content-type': 'text/html', 'x-russet-fragment': '1' } })
    window.resolve(reply('<strong>Current</strong>'))
    await second.finished
    stale(reply('Obsolete'))
    await first.finished
    window.clearList = second.abort
  })
  assert.deepEqual(await page.evaluate(() => window.calls), Array(2).fill({ url: list, cache: 'no-store' }))
  assert.equal(await page.locator('strong').innerText(), 'Current')
  await page.evaluate(() => window.clearList())
  await page.getByText(fallback).waitFor()
  assert.deepEqual(errors, [])
} finally {
  await browser.close()
}
