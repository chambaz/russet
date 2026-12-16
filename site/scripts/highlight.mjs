import { glob, readFile, writeFile } from 'node:fs/promises'
import { parse } from 'parse5'
import { bundledLanguages, codeToHtml } from 'shiki'

// Only replace the text inside a code fence. Keep captions, tabindex, language
// classes and the rest of the exported HTML byte-for-byte intact.
function* fences(node) {
  if (node.tagName === 'code' && node.parentNode.tagName === 'pre') {
    const classes = node.attrs.find(attr => attr.name === 'class')?.value
    const lang = classes?.match(/(?:^|\s)language-(\S+)/)?.[1]
    const [text] = node.childNodes
    if (lang && Object.hasOwn(bundledLanguages, lang)
        && node.childNodes.length === 1 && text.nodeName === '#text') {
      yield { lang, text }
    }
  }
  for (const child of node.childNodes ?? []) yield* fences(child)
}

for await (const path of glob('_site/**/*.html')) {
  const html = await readFile(path, 'utf8')
  const document = parse(html, { sourceCodeLocationInfo: true })
  let output = ''
  let offset = 0
  for (const { lang, text } of fences(document)) {
    const { startOffset, endOffset } = text.sourceCodeLocation
    const tokens = await codeToHtml(text.value, {
      lang,
      themes: { light: 'github-light', dark: 'github-dark' },
      defaultColor: 'light-dark()',
      structure: 'inline',
    })
    // Shiki's inline renderer uses breaks. Keep literal newlines for copying.
    output += html.slice(offset, startOffset) + tokens.replaceAll('<br>', '\n')
    offset = endOffset
  }
  if (offset) await writeFile(path, output + html.slice(offset))
}
