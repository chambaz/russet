const search = document.querySelector('input[type="search"]')
const list = document.querySelector('main ul')

async function loadSearch() {
  const response = await fetch(search.dataset.index)
  if (!response.ok) return
  const chapters = await response.json()
  search.disabled = false
  search.addEventListener('input', () => {
    const query = search.value.trim().toLowerCase()
    const matches = chapters.filter(({ title, content }) =>
      (title + ' ' + content).toLowerCase().includes(query))
    list.replaceChildren(...matches.map(({ url, title }) => {
      const link = document.createElement('a')
      link.href = url
      link.textContent = title
      const item = document.createElement('li')
      item.append(link)
      return item
    }))
    if (!matches.length) list.textContent = 'No matching chapters'
  })
}

loadSearch().catch(() => { search.closest('label').hidden = true })
