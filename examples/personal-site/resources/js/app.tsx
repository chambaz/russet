/// <reference types="vite/client" />
import { createInertiaApp, Head, Link, router, useForm, usePage } from '@inertiajs/react'
import { hybridOptions, published, staticOptions } from 'russet-inertia'
import { useState, type ReactNode } from 'react'

const base = import.meta.env.VITE_HYBRID_BASE
type Term = { name: string; permalink: string; count: number }
type Post = { title: string; date?: string; description?: string; permalink: string; terms: { tags: Term[] } }
type Props = {
  russet?: { base: string }
  reader?: string
  slug: string
  page: Post
  posts: Post[]
  term: Term
  terms: Term[]
  content: string
  pagination: { previous?: string; next?: string }
}

function usePath() {
  const { russet } = usePage<Props>().props
  return (path: string) => published(russet?.base ?? base ?? '/', path)
}

function Layout({ children }: { children: ReactNode }) {
  const path = usePath()
  const [large, setLarge] = useState(false)
  return (
    <>
      <Head>
        <link rel="stylesheet" href={path('/css/site.css')} />
        <link rel="alternate" type="application/rss+xml" title="Blog" href={path('/rss.xml')} />
        <link rel="alternate" type="application/atom+xml" title="Blog" href={path('/atom.xml')} />
      </Head>
      <header>
        <Link className="brand" href={path('/')}>
          Russet<span>.</span>
        </Link>
        <nav aria-label="Main">
          <Link href={path('/about/')} prefetch>About</Link>
          <Link href={path('/projects/rust/')}>Projects</Link>
          <Link href={path('/blog/')}>Blog</Link>
          <Link href={path('/tags/')}>Tags</Link>
          {base && <Link href={path('/account')}>Account</Link>}
          <a href={path('/rss.xml')}>RSS</a>
          <button aria-pressed={large} onClick={() => setLarge(!large)}>
            Large text
          </button>
        </nav>
      </header>
      <main style={{ fontSize: large ? '125%' : undefined }}>{children}</main>
      <footer>Built with Laravel Rust · Published as static HTML</footer>
    </>
  )
}

function StartSession() {
  const path = usePath()
  const form = useForm({ name: '' })
  return (
    <form onSubmit={event => { event.preventDefault(); form.post(path('/account/start')) }}>
      <label>Name <input value={form.data.name} onChange={e => form.setData('name', e.target.value)} /></label>
      {form.errors.name && <p role="alert">{form.errors.name}</p>}
      <button disabled={form.processing}>Start reading</button>
    </form>
  )
}

function Portfolio({ slug, page, posts, pagination, term, terms, content, reader }: Props) {
  const path = usePath()
  const { component } = usePage()
  return (
    <>
      {component === 'Start' && <StartSession />}
      {component === 'Account' && (
        <>
          <h1>Welcome, {reader}</h1>
          <Link href="https://example.org/account">Reader directory</Link>
          <Link method="post" href={path('/account/logout')} onBefore={() => router.clearHistory()}>Sign out</Link>
        </>
      )}
      {component === 'Home' && (
        <>
          <p className="kicker">A ROUTE-FIRST STATIC WEBSITE</p>
          <h1>
            Build with Laravel.
            <br />
            <em>Publish anywhere.</em>
          </h1>
          <p>One application, native Rust routes, Markdown content, and no runtime required at deployment.</p>
          <Link className="button" href={path('/blog/')}>
            Read the blog →
          </Link>
        </>
      )}
      {component === 'About' && (
        <>
          <p className="kicker">NATIVE LARAVEL ROUTE</p>
          <h1>About</h1>
          <p>This page is rendered by a normal Laravel Rust application handler, then exported to HTML.</p>
        </>
      )}
      {component === 'Project' && (
        <>
          <p className="kicker">PARAMETERIZED ROUTE</p>
          <h1>{slug}</h1>
          <p>A project rendered by a Laravel handler with a route parameter.</p>
          <nav aria-label="Projects">
            {['Rust', 'Laravel', 'Russet'].map((name) => (
              <Link key={name} href={path(`/projects/${name.toLowerCase()}/`)}>
                {name}
              </Link>
            ))}
          </nav>
        </>
      )}
      {page && (
        <>
          <p className="kicker">MARKDOWN ARTICLE</p>
          <h1>{page.title}</h1>
          {page.date && <time>{page.date}</time>}
          {page.terms.tags.map((tag) => (
            <Link className="tag" key={tag.permalink} href={path(tag.permalink)}>
              #{tag.name}
            </Link>
          ))}
          <article dangerouslySetInnerHTML={{ __html: content }} />
          <Link href={path('/blog/')}>← All posts</Link>
        </>
      )}
      {terms && (
        <>
          <p className="kicker">TAXONOMY</p>
          <h1>Tags</h1>
          <ul>
            {terms.map((tag) => (
              <li key={tag.permalink}>
                <Link href={path(tag.permalink)}>{tag.name}</Link> ({tag.count})
              </li>
            ))}
          </ul>
        </>
      )}
      {posts && (
        <>
          <p className="kicker">{term ? 'TAG' : 'MARKDOWN COLLECTION'}</p>
          <h1>{term?.name ?? 'Blog'}</h1>
          {posts.map((post) => (
            <article className="entry" key={post.permalink}>
              {post.date && <time>{post.date}</time>}
              <h2>
                <Link href={path(post.permalink)}>{post.title}</Link>
              </h2>
              {post.description && <p>{post.description}</p>}
            </article>
          ))}
          <nav aria-label="Pagination">
            {pagination.previous && (
              <Link rel="prev" href={path(pagination.previous)}>
                Newer
              </Link>
            )}
            {pagination.next && (
              <Link rel="next" href={path(pagination.next)}>
                Older
              </Link>
            )}
          </nav>
          {term && <Link href={path('/tags/')}>← All tags</Link>}
        </>
      )}
    </>
  )
}

Portfolio.layout = (page: ReactNode) => <Layout>{page}</Layout>
const options = base ? hybridOptions({ base, livePaths: ['/account'] }) : staticOptions()
void createInertiaApp({ serverHead: true, resolve: () => Portfolio, ...options })
