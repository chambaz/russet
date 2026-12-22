import { mountFragments } from './fragments.js'

let task = mountFragments()
window.addEventListener('pagehide', () => task.abort())
window.addEventListener('pageshow', event => {
  if (event.persisted) task = mountFragments()
})
