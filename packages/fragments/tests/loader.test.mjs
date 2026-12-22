import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'

const moduleText = await readFile(new URL('../loader.js', import.meta.url), 'utf8')
const { mountFragments } = await import('data:text/javascript,' + encodeURIComponent(moduleText))

function harness(path = '/account/menu') {
  globalThis.location = { origin: 'https://example.com' }
  globalThis.CustomEvent = class {
    constructor(type, options) {
      this.type = type
      this.detail = options?.detail
    }
  }
  const calls = []
  const element = {
    dataset: { russetFragment: path },
    textContent: 'Loading account…',
    attrs: ['aria-busy'],
    removeAttribute(name) { this.attrs = this.attrs.filter(a => a !== name) },
    dispatchEvent(event) { calls.push({ event: event.type }) },
    replaceChildren(nodes) { this.nodes = nodes },
  }
  globalThis.document = {
    documentElement: { dataset: { basePath: '/demo/' } },
    createElement() {
      return {
        set innerHTML(content) { this.value = content },
        content: { cloneNode() { return { value: 'trusted fragment' } } },
      }
    },
  }
  globalThis.fetch = async (url, options) => {
    calls.push({ url: url.href, options })
    return {
      ok: true,
      headers: { get(name) { return name === 'content-type' ? 'text/html; charset=utf-8' : null } },
      async text() { return '<p>Hi!</p>' },
    }
  }
  return { element, calls, root: { querySelectorAll() { return [element] } } }
}

test('mounts only explicitly marked, same-origin fragments', async () => {
  const { element, calls, root } = harness()
  const task = mountFragments(root)
  assert.equal(typeof task.abort, 'function')
  await task.finished
  assert.equal(calls[0].url, 'https://example.com/demo/account/menu')
  assert.equal(calls[0].options.credentials, 'same-origin')
  assert.equal(calls[0].options.cache, 'no-store')
  assert.equal(calls[0].options.redirect, 'error')
  assert(!element.attrs.includes('aria-busy'))
  assert.equal(element.nodes.value, 'trusted fragment')
  assert(calls.some(x => x.event === 'russet:fragment-loaded'))
})

test('invalid paths cannot trigger a network request', async () => {
  const { element, calls, root } = harness('/account/%2e%2e/private')
  await mountFragments(root).finished
  assert(!calls.some(x => x.url))
  assert.equal(element.dataset.russetFragmentError, 'true')
  assert.equal(element.textContent, 'Loading account…')
  assert(calls.some(x => x.event === 'russet:fragment-error'))
})

test('untrusted content types fail closed to the fallback', async () => {
  const { element, root } = harness()
  globalThis.fetch = async () => ({
    ok: true, headers: { get: () => 'application/json' }, text: async () => '{"secret":true}',
  })
  await mountFragments(root).finished
  assert.equal(element.nodes, undefined)
  assert.equal(element.dataset.russetFragmentError, 'true')
})
