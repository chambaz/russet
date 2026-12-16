import assert from 'node:assert/strict'
import { createRequire } from 'node:module'

const require = createRequire(new URL('../examples/personal-site/package.json', import.meta.url))
const { chromium } = require('playwright')
const base = process.argv[2]
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
try {
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  page.on('console', message => {
    if (message.type() === 'error') errors.push(message.text())
  })
  async function checkMoon() {
    await page.getByRole('heading', { name: 'Moon', exact: true }).waitFor()
    await page.waitForFunction(() => document.title.startsWith('Moon'))
  }
  await page.goto(base)
  await page.waitForFunction(() => history.state?.page)
  const toggle = page.getByRole('button', { name: 'Large text' })
  await toggle.click()
  const [response] = await Promise.all([
    page.waitForResponse(base + '_russet/inertia/moon/index.json'),
    page.getByRole('link', { name: 'Moon' }).click(),
  ])
  assert.equal(response.status(), 200)
  await page.waitForURL(base + 'moon/')
  await checkMoon()
  assert.equal(await toggle.getAttribute('aria-pressed'), 'true')
  const deepLink = base + 'moon/?ref=demo'
  await page.goto(deepLink)
  await page.waitForFunction(() => history.state?.page)
  await page.reload()
  await page.waitForFunction(() => history.state?.page)
  await checkMoon()
  assert.equal(page.url(), deepLink)
  assert.deepEqual(errors, [])
  const plain = await browser.newPage({ javaScriptEnabled: false })
  await plain.goto(deepLink)
  assert.equal(await plain.textContent('h1'), 'Moon')
  await plain.getByRole('link', { name: 'Night sky' }).click()
  assert.equal(plain.url(), base)
  if (process.argv.includes('--markdown')) {
    await page.getByRole('link', { name: 'First light' }).click()
    await page.waitForURL(base + 'posts/hello/')
    assert.equal(await page.textContent('h1'), 'First light')
    assert.equal(await page.getByRole('link', { name: 'Subscribe via Atom' }).getAttribute('href'),
      new URL(base).pathname + 'atom.xml')
    await page.getByRole('link', { name: 'Field notes' }).click()
    await page.waitForURL(base)
    await page.waitForFunction(() => history.state?.page)
    assert.deepEqual(errors, [])
    const result = await plain.goto(base + 'posts/second-light/')
    assert.equal(result.status(), 200)
    assert.equal(await plain.textContent('h1'), 'Second light')
    const missing = await plain.goto(base + 'missing/path/')
    assert.equal(missing.status(), 404)
    assert.equal(await plain.textContent('h1'), 'Page not found')
    const stylesheet = await plain.locator('link[rel="stylesheet"]').getAttribute('href')
    assert.equal(new URL(stylesheet, plain.url()).pathname, new URL('site.css', base).pathname)
    assert.ok(await plain.evaluate(() => [...document.styleSheets].some(sheet => sheet.cssRules.length)))
    await plain.getByRole('link', { name: 'Return to the notebook' }).click()
    assert.equal(plain.url(), base)
  }
} finally {
  await browser.close()
}
