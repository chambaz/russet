import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const base = process.argv[2]
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
try {
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  page.on('console', m => {
    if (['warning','error'].includes(m.type())) errors.push(m.text())
  })
  page.setDefaultTimeout(4000)
  await page.goto(base + 'projects/rust/')
  await page.waitForFunction(() => history.state?.page)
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
  await page.route('**/_russet/inertia/about/index.json', route => route.fulfill({ status: 200, contentType: 'text/html', body: 'Missing' }))
  await page.evaluate(() => { window.original = true })
  await page.getByText('About').click()
  await page.waitForURL(base + 'about/')
  assert.equal(await page.evaluate(() => window.original), undefined)
} finally {
  await browser.close()
}
