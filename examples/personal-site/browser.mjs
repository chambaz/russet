import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const base = process.argv[2]
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
try {
  const page = await browser.newPage()
  const errors = []
  const aboutJson = base + '_russet/inertia/about/index.json'
  page.on('pageerror', e => errors.push(e.message))
  page.on('console', m => {
    if (m.location().url === aboutJson && m.text().includes('404')) return
    if (['warning','error'].includes(m.type())) errors.push(m.text())
  })
  page.setDefaultTimeout(4000)
  const deepLink = base + 'projects/rust/?q=a%20b&q=c#intro'
  await page.goto(deepLink)
  await page.waitForFunction(() => history.state?.page)
  assert.equal(page.url(), deepLink)
  await page.reload()
  await page.waitForFunction(() => history.state?.page)
  assert.equal(page.url(), deepLink)
  await page.getByRole('button').click()
  await page.evaluate(() => { window.original = true })
  async function verify(path, title) {
    await page.waitForURL(base + path)
    await page.waitForFunction(t => document.title === t, title)
    assert.equal(await page.locator('title').count(), 1)
    const canonical = await page.locator('link[rel="canonical"]').getAttribute('href')
    assert.equal(new URL(canonical).pathname, new URL(base + path).pathname)
    assert.equal(await page.getByRole('button').getAttribute('aria-pressed'), 'true')
    assert.equal(await page.evaluate(() => window.original), true)
  }
  await page.getByText('Blog', { exact: true }).press('Enter')
  await verify('blog/', 'Blog')
  await page.getByText('Field notes').click()
  await verify('blog/field-notes/', 'Field notes')
  assert.equal(await page.getByText('printable checklist').evaluate(a => a.href), base + 'blog/field-notes/checklist.txt')
  assert.equal(await page.getByText('packing list').evaluate(a => a.href), base + 'blog/field-notes/PACKING')
  assert.equal(await page.getByText('site credits').evaluate(a => a.href), base + 'CREDITS')
  await page.goBack()
  await verify('blog/', 'Blog')
  await page.goForward()
  await verify('blog/field-notes/', 'Field notes')
  await page.reload()
  await page.locator('article #packing-a-page').waitFor()
  assert.deepEqual(errors, [])
  const reader = await browser.newPage({ javaScriptEnabled: false })
  await reader.goto(base + 'blog/field-notes/')
  assert.equal(await reader.locator('article h2').innerText(), 'Packing a page')
  for (const inFlight of [false, true]) {
    await page.goto(base + 'blog/field-notes/')
    await page.waitForFunction(() => history.state?.page)
    await page.evaluate(() => {
      window.original = true
      document.addEventListener('inertia:prefetched', () => { window.prefetched = true }, { once: true })
    })
    const about = page.getByText('About', { exact: true })
    const pending = Promise.withResolvers()
    await page.route(aboutJson, pending.resolve, { times: 1 })
    await about.hover()
    const route = await pending.promise
    if (inFlight) await about.click()
    await route.fulfill(inFlight ? { status: 200, contentType: 'text/html', body: 'Missing' } : { status: 404 })
    if (!inFlight) {
      await page.waitForFunction(() => window.prefetched)
      assert.equal(page.url(), base + 'blog/field-notes/')
      await about.click()
    }
    await page.waitForURL(base + 'about/')
    assert.equal(await page.evaluate(() => window.original), undefined)
    await page.mouse.move(0, 0)
  }
  assert.deepEqual(errors, [])
} finally {
  await browser.close()
}
