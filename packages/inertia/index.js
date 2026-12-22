import { getInitialPageFromDOM, HttpCancelledError, http } from '@inertiajs/core'

export function published(base, path) {
  if (!path.startsWith('/') || path.startsWith('//')) throw new Error('Expected an application path')
  return base + path.slice(1)
}

function target(url, base) {
  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password ||
      /%2f|%5c|%(?![\da-f]{2})|\/\//i.test(url.pathname)) {
    throw new Error('Invalid static visit URL')
  }
  if (url.origin !== location.origin || !url.pathname.startsWith(base)) return null
  const path = url.pathname.slice(base.length)
  const file = path.endsWith('.html') ? path : `${path}${path && !path.endsWith('/') ? '/' : ''}index.html`
  return {
    json: `${base}_russet/inertia/${file.slice(0, -5)}.json`,
    canonical: base + file.replace(/(^|\/)index\.html$/, '$1'),
  }
}

function documentVisit(visit) {
  return { status: 409, data: '', headers: { 'x-inertia-location': visit.href } }
}

export function staticOptions(id = 'app') {
  if (typeof document === 'undefined' || !document.querySelector('meta[name="russet-static"][content="1"]'))
    return {}
  const page = getInitialPageFromDOM(id)
  if (!page) throw new Error(`Missing static Inertia page for ${id}`)
  // Inertia restores the hash itself, but replaces the initial history entry
  // with the exported URL before the application can read its query.
  page.url += location.search
  return { page, http: client(page) }
}

/**
 * Opt-in static/live Inertia navigation for an application that serves exported pages
 * beside its live Laravel routes on the same origin.
 *
 * Explicit live paths are always handled by Inertia's original HTTP client.
 * Everything else retains Russet's fail-closed, credential-free static client,
 * including full-document fallback for missing or stale exports.
 *
 * Call when configuring createInertiaApp, before Inertia installs the returned
 * client. This captures the original HTTP client instead of recursing.
 */
export function hybridOptions({ id = 'app', base = '/', livePaths = [] } = {}) {
  if (typeof document === 'undefined') return {}
  if (!base.startsWith('/') || !base.endsWith('/') || base.startsWith('//') ||
      /[?#\\]/.test(base) || /(?:^|\/)\.\.?\//.test(base)) {
    throw new Error('Expected a canonical, slash-terminated application base')
  }
  const paths = livePaths.map((path) => {
    if (typeof path !== 'string' || !path.startsWith('/') || path.startsWith('//') ||
        /[?#\\]/.test(path) || /(?:^|\/)\.\.?\//.test(path)) {
      throw new Error('Expected an absolute application path for each live route')
    }
    return path.replace(/\/$/, '') || '/'
  })
  const live = http.getClient()
  const page = getInitialPageFromDOM(id)
  if (!page) throw new Error(`Missing Inertia page for ${id}`)
  const staticPage = !!document.querySelector('meta[name="russet-static"][content="1"]')
  if (staticPage) {
    if (page.props?.russet?.base !== base) {
      throw new Error('Hybrid base does not match the exported Russet mount')
    }
    page.url += location.search
  }
  const staticHttp = client(page, base)
  return {
    page,
    http: {
      request(config) {
        const url = new URL(config.url, location.href)
        if (url.origin !== location.origin || !url.pathname.startsWith(base)) {
          return Promise.resolve(documentVisit(url))
        }
        const path = '/' + url.pathname.slice(base.length)
        if (paths.some((prefix) => path === prefix || (prefix !== '/' && path.startsWith(prefix + '/')) ||
            prefix === '/')) {
          // Live visits require the normal Inertia protocol, including sessions,
          // version checks, redirects, partial reloads and non-GET methods.
          return live.request(config)
        }
        return staticHttp.request(config)
      },
    },
  }
}

export function staticClient() {
  // Older integrations did not specify a root ID.
  const id = typeof document !== 'undefined' && document.querySelector('script[data-page]')?.dataset?.page
  return staticOptions(id || 'app').http
}

function client(initial, baseOverride) {
  const base = baseOverride ?? initial.props.russet.base
  return {
    async request({ method, url, headers, signal }) {
      const h = new Headers(headers)
      if (method !== 'get' || h.has('x-inertia-partial-component') || !h.has('x-inertia')) {
        throw new Error('Static Inertia supports full GET visits only. Use a separate client for live APIs.')
      }
      const visit = new URL(url, location.href)
      if (signal?.aborted) throw new HttpCancelledError()
      const destination = target(visit, base)
      if (!destination) return documentVisit(visit)
      const { json, canonical } = destination
      try {
        const response = await fetch(json, { signal, credentials: 'omit', redirect: 'error' })
        if (response.status !== 200 || !/^application\/json\b/i.test(response.headers.get('content-type'))) {
          throw new Error('Missing page')
        }
        const page = await response.json()
        if (
          signal?.aborted ||
          page.url !== canonical ||
          page.version !== initial.version ||
          typeof page.component !== 'string' ||
          !page.component ||
          page.props?.russet?.base !== base ||
          page.props.russet.version !== 1
        )
          throw new Error('Invalid page')
        page.url += visit.search
        return {
          status: 200,
          data: JSON.stringify(page),
          headers: {
            'x-inertia': 'true',
            'content-type': 'application/json',
          },
        }
      } catch {
        if (signal?.aborted) throw new HttpCancelledError()
        // Inertia stores a prefetched response until a visit consumes it. Reporting
        // cancellation instead would leave the prefetch unresolved.
        return documentVisit(visit)
      }
    },
  }
}
