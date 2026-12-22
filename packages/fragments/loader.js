/**
 * Opt-in browser enhancement for static pages with live Laravel fragments.
 *
 * This client deliberately does not discover or prerender a route. Only
 * data-russet-fragment placeholders are fetched, from the same origin, through
 * ordinary GET requests with same-origin cookies.
 */
const loaded = new WeakSet()

function destination(path, base) {
  if (typeof path !== 'string' || !path.startsWith('/') || path.startsWith('//') ||
      path.includes('%') || /[?#\\]/.test(path) || /(?:^|\/)\.\.?\//.test(path) || path.includes('//')) {
    throw new Error('Fragment URL must be an absolute application path')
  }
  if (!base.startsWith('/') || !base.endsWith('/') || base.startsWith('//') ||
      /[?#\\]/.test(base)) {
    throw new Error('Invalid site base path')
  }
  const url = new URL(base + path.slice(1), location.origin)
  if (url.origin !== location.origin || !url.pathname.startsWith(base)) {
    throw new Error('Fragment must stay within the published site origin and mount')
  }
  return url
}

/**
 * Enhance inert fragment placeholders, returning an abort handle and completion promise.
 * Call again after client-side navigation; previously loaded nodes are skipped.
 *
 * The live endpoint MUST respond with trusted HTML and set
 * Cache-Control: private, no-store for personalized content.
 */
export function mountFragments(root = document, { base = document.documentElement.dataset.basePath || '/' } = {}) {
  const controller = new AbortController()
  const nodes = root.querySelectorAll('[data-russet-fragment]')
  const finished = Promise.all([...nodes].map(async (element) => {
    if (loaded.has(element)) return
    loaded.add(element)
    try {
      const url = destination(element.dataset.russetFragment, base)
      const response = await fetch(url, {
        method: 'GET',
        credentials: 'same-origin',
        cache: 'no-store',
        redirect: 'error',
        signal: controller.signal,
        headers: { Accept: 'text/html', 'X-Russet-Fragment': '1' },
      })
      if (!response.ok || !/^text\/html\b/i.test(response.headers.get('content-type') || '')) {
        throw new Error('Fragment endpoint returned no HTML')
      }
      // Only insert HTML from your trusted Laravel endpoint. Never use this
      // loader to display user-supplied or third-party raw HTML.
      const html = await response.text()
      if (html.length > 262144) throw new Error('Fragment exceeds 256 KiB character limit')
      const template = document.createElement('template')
      template.innerHTML = html
      if (controller.signal.aborted) return
      element.replaceChildren(template.content.cloneNode(true))
      delete element.dataset.russetFragmentError
      element.removeAttribute('aria-busy')
      element.dispatchEvent(new CustomEvent('russet:fragment-loaded', { bubbles: true }))
    } catch (error) {
      if (controller.signal.aborted) return
      element.removeAttribute('aria-busy')
      element.dataset.russetFragmentError = 'true'
      loaded.delete(element)
      element.dispatchEvent(new CustomEvent('russet:fragment-error', { bubbles: true, detail: error }))
    }
  }))
  return { abort: () => controller.abort(), finished }
}

// Applications can call mountFragments() after each Inertia page navigation.
// The library installs no global watchers and has no side effects on import.
