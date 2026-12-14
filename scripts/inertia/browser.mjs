import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
try {
  const base = `${process.argv[2]}/demo/`
  const page = await browser.newPage()
  page.setDefaultTimeout(5000)
  const errors = []
  const requests = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', message => {
    if (['warning', 'error'].includes(message.type())) errors.push(message.text())
  })
  page.on('response', response => {
    if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`)
  })
  page.on('request', request => requests.push(new URL(request.url()).pathname))

  async function verify(path, title) {
    await page.waitForURL(base + path)
    await page.waitForFunction(expected => document.title === expected, `${title} · Proof`)
    assert.equal(await page.locator('title').count(), 1)
    assert.equal(await page.evaluate(() => window.firstDocument), true)
  }

  await page.goto(base)
  await page.waitForFunction(() => history.state?.page)
  await page.evaluate(() => { window.firstDocument = true })
  assert.equal(await page.locator('h1').innerText(), 'Proof 0.3.0')
  await page.getByText('About').click()
  await verify('about/', 'About')
  await page.getByText('Read').click()
  await verify('posts/first/', 'First post')
  assert.equal(await page.locator('article strong').innerText(), 'Markdown')
  assert.deepEqual(requests.filter(path => path.endsWith('.json')), [
    '/demo/_russet/inertia/about/index.json',
    '/demo/_russet/inertia/posts/first/index.json',
  ])
  await page.goBack()
  await verify('about/', 'About')
  await page.goForward()
  await verify('posts/first/', 'First post')
  await page.reload()
  await page.evaluate(() => { window.firstDocument = true })
  await page.getByText('Home').click()
  await verify('', 'Home')
  await page.getByText('Plain').click()
  await page.waitForURL(base + 'plain/')
  assert.equal(await page.title(), 'Plain')
  assert.deepEqual(errors, [])
  const reader = await browser.newPage({ javaScriptEnabled: false })
  await reader.goto(base + 'posts/first/')
  assert.equal(await reader.locator('article strong').innerText(), 'Markdown')
  assert.equal(await reader.title(), 'First post · Proof')
} finally {
  await browser.close()
}
