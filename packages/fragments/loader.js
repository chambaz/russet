const owners = new WeakMap()

function validPath(path) {
  return path.startsWith('/') && !/[\p{Cc} ?#%\\]|\/\/|\/\.{1,2}(?:\/|$)/u.test(path)
}

async function readFragment(response) {
  const type = response.headers.get('content-type')?.split(';')[0].trim().toLowerCase()
  if (response.status !== 200 || type !== 'text/html' ||
      response.headers.get('x-russet-fragment') !== '1' || !response.body) {
    await response.body?.cancel()
    throw new Error('Expected an HTML fragment')
  }
  // Limit decoded response bytes even for compressed or chunked responses.
  const reader = response.body.getReader()
  const decoder = new TextDecoder('utf-8', { fatal: true })
  let remaining = 256 * 1024
  let html = ''
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return html + decoder.decode()
      remaining -= value.byteLength
      if (remaining < 0) throw new Error('Fragment exceeds 256 KiB')
      html += decoder.decode(value, { stream: true })
    }
  } finally {
    await reader.cancel()
  }
}

/** Load trusted Laravel HTML once per node. Abort on unmount or session change. */
export function mountFragments(root = document, { base = document.documentElement.dataset.basePath || '/' } = {}) {
  let decoded
  try { decoded = decodeURIComponent(base) } catch { decoded = null }
  if (!decoded || typeof base !== 'string' || !base.startsWith('/') || !base.endsWith('/') ||
      /[?#\\\p{Cc}]|\/\/|%2f|%5c/iu.test(base) ||
      /[\p{Cc}]|\/\.{1,2}\//u.test(decoded)) {
    throw new Error('Invalid fragment mount')
  }
  base = new URL(base, location.origin).pathname
  const controller = new AbortController()
  const { signal } = controller
  const nodes = root.querySelectorAll('[data-russet-fragment]')
  const finished = Promise.all([...nodes].map(async element => {
    if (owners.has(element)) return
    const path = element.dataset.russetFragment
    owners.set(element, signal)
    element.setAttribute('aria-busy', 'true')
    delete element.dataset.russetFragmentError
    let fallback
    function reset() {
      if (owners.get(element) !== signal) return
      owners.delete(element)
      element.removeAttribute('aria-busy')
      if (fallback) element.replaceChildren(...fallback)
    }
    signal.addEventListener('abort', reset, { once: true })
    try {
      if (!validPath(path)) throw new Error('Invalid fragment path')
      const url = new URL(base + path.slice(1), location.origin)
      const html = await readFragment(await fetch(url, {
        credentials: 'same-origin',
        cache: 'no-store',
        redirect: 'error',
        signal: AbortSignal.any([signal, AbortSignal.timeout(10000)]),
        headers: { Accept: 'text/html', 'X-Russet-Fragment': '1' },
      }))
      if (signal.aborted) return
      if (!element.isConnected || element.dataset.russetFragment !== path) return reset()
      const template = document.createElement('template')
      template.innerHTML = html
      fallback = [...element.childNodes]
      element.replaceChildren(template.content)
      element.removeAttribute('aria-busy')
      element.dispatchEvent(new CustomEvent('russet:fragment-loaded', { bubbles: true }))
    } catch (error) {
      if (signal.aborted) return
      reset()
      if (!element.isConnected || element.dataset.russetFragment !== path) return
      element.dataset.russetFragmentError = 'true'
      element.dispatchEvent(new CustomEvent('russet:fragment-error', { bubbles: true, detail: error }))
    }
  }))
  return { abort: () => controller.abort(), finished }
}
