---
title: Search a static site
label: Search
description: Generate a public JSON index and filter it in the browser without a search server.
---

## Select the documents

In the [notes starter](/docs/structure/), insert this call immediately after `.route("/404.html")` in `src/lib.rs`:

```rust
.search(russet::Search::new("/search.json").collection("posts"))
```

Run `cargo run -- russet:build`. Open `_site/search.json`. Each element has a `title`, `url`, `collection`, optional `description`, plain text `content`, `headings` and `tags`. The URL already includes the deployment prefix.

Repeat `.collection()` for more collections or omit it to include all of them. Add `search: false` to an entry to omit it from search. That setting does not hide its page. Drafts and future entries stay out of the index even in a draft build.

## Add a search box

In `resources/views/home.html`, insert this before `{% endblock %}`. The original post list stays available if the download fails or the visitor has JavaScript disabled.

```html
<label>Find a post <input id="query" type="search" disabled></label>
<p id="status" role="status"></p>
<ul id="matches"></ul>
<script type="module">
  const input = document.querySelector('#query')
  const status = document.querySelector('#status')
  const results = document.querySelector('#matches')
  try {
    const response = await fetch('{{ site.base_path }}search.json')
    if (!response.ok) throw new Error('Search index unavailable')
    const posts = await response.json()
    input.disabled = false
    input.addEventListener('input', () => {
      const term = input.value.trim().toLowerCase()
      results.replaceChildren()
      status.textContent = ''
      if (!term) return
      for (const post of posts) {
        if (!`${post.title} ${post.content}`.toLowerCase().includes(term)) continue
        const link = document.createElement('a')
        link.href = post.url
        link.textContent = post.title
        results.appendChild(document.createElement('li')).append(link)
      }
      status.textContent = `Matches: ${results.childElementCount}`
    })
  } catch {
    status.textContent = 'Search unavailable. Browse the posts above.'
  }
</script>
```

Rebuild, run `cargo run -- russet:serve` and search for `light` on the home page. Follow the result. If you edited the first title, search for a word in the new title instead.

## Larger catalogs

The browser downloads the whole index. Check its size before loading it on every page. For a large site, load it on a dedicated search page or on first focus. The generated response is subject to `max_body`. Use a [search provider](/docs/configuration/#include-application-routes) for non-Markdown records and `.unique_urls(true)` to catch duplicate destinations.
