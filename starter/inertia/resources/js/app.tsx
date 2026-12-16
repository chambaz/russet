import { createInertiaApp, Link, usePage } from '@inertiajs/react'
import { useState, type ReactNode } from 'react'
import { published, staticOptions } from 'russet-inertia'

type ArticleProps = { title: string; description: string; path: string; next: string }

function Article({ title, description, path, next }: ArticleProps) {
  const { russet } = usePage<{ russet?: { base: string } }>().props
  const base = russet?.base ?? '/'
  return (
    <article>
      <h1>{title}</h1>
      <p>{description}</p>
      <Link href={published(base, path)}>{next}</Link>
      <footer><a href={published(base, '/posts/hello/')}>First light</a> · Markdown</footer>
    </article>
  )
}

function Reader({ children }: { children: ReactNode }) {
  const [large, setLarge] = useState(false)
  return (
    <main style={{ fontSize: large ? '150%' : '100%' }}>
      <button aria-pressed={large} onClick={() => setLarge(!large)}>Large text</button>
      {children}
    </main>
  )
}

Article.layout = (page: ReactNode) => <Reader>{page}</Reader>

void createInertiaApp({
  serverHead: true,
  ...staticOptions(),
  resolve: () => Article,
})
