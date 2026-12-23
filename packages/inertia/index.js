import { getInitialPageFromDOM, HttpCancelledError, http } from '@inertiajs/core'

export function published(base, path) {
  if (!path.startsWith('/') || path.startsWith('//')) throw new Error('Expected an application path')
  return base + path.slice(1)
}

function applicationPath(url, base) {
  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password ||
      /%2f|%5c|%(?![\da-f]{2})|\/\//i.test(url.pathname)) {
    throw new Error('Invalid static visit URL')
  }
  if (url.origin !== location.origin || !url.pathname.startsWith(base)) return null
  return '/' + url.pathname.slice(base.length)
}

function target(path, base) {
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
  return { page, http: client(page, page.props.russet.base) }
}

function validPath(path) {
  return typeof path === 'string' && path.startsWith('/') &&
    !/[?#\\%]|\/\/|\/\.{1,2}(?:\/|$)/.test(path) &&
    new URL(path, location.origin).pathname === path
}

export function hybridOptions({ id = 'app', base = '/', livePaths = [] } = {}) {
  if (typeof document === 'undefined') return {}
  let decoded
  try { decoded = decodeURIComponent(base) } catch { decoded = null }
  if (!decoded || typeof base !== 'string' || !base.startsWith('/') || !base.endsWith('/') ||
      /[?#\\\p{Cc}]|\/\/|%2f|%5c/iu.test(base) ||
      /[\p{Cc}]|\/\.{1,2}\//u.test(decoded)) {
    throw new Error('Expected a canonical, slash-terminated application base')
  }
  base = new URL(base, location.origin).pathname
  const paths = livePaths.map((path) => {
    if (!validPath(path) || path === '/') {
      throw new Error('Expected a live application path below the root')
    }
    return path.replace(/\/$/, '')
  })
  const page = getInitialPageFromDOM(id)
  if (!page) throw new Error(`Missing Inertia page for ${id}`)
  const staticPage = !!document.querySelector('meta[name="russet-static"][content="1"]')
  if (staticPage) {
    if (page.props?.russet?.base !== base) {
      throw new Error('Hybrid base does not match the exported Russet mount')
    }
    page.url += location.search
  }
  // Capture the client before createInertiaApp installs our adapter.
  return { page, http: client(page, base, paths, http.getClient()) }
}

export function staticClient() {
  // Older integrations did not specify a root ID.
  const id = typeof document !== 'undefined' && document.querySelector('script[data-page]')?.dataset?.page
  return staticOptions(id || 'app').http
}

function client(initial, base, paths = [], live) {
  return {
    async request(config) {
      const { method, url, headers, signal } = config
      if (signal?.aborted) throw new HttpCancelledError()
      const visit = new URL(url, location.href)
      const path = applicationPath(visit, base)
      if (path && paths.some(prefix => path === prefix || path.startsWith(prefix + '/'))) {
        return live.request({ ...config, url: visit.href })
      }
      const h = new Headers(headers)
      if (method !== 'get' || h.has('x-inertia-partial-component') || !h.has('x-inertia')) {
        throw new Error('Static Inertia supports full GET visits only. Use a separate client for live APIs.')
      }
      if (!path) return documentVisit(visit)
      const { json, canonical } = target(path.slice(1), base)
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
