import { spawn } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { once } from 'node:events'
import { access, stat } from 'node:fs/promises'
import { createServer } from 'node:net'
import { setTimeout as delay } from 'node:timers/promises'

const env = process.env
try {
  process.loadEnvFile()
} catch (error) {
  if (error.code !== 'ENOENT') throw error
}
env.APP_URL ||= 'http://localhost:3000'
env.ASSET_URL = new URL(env.APP_URL).pathname.replace(/\/$/, '')
env.APP_KEY ||= `base64:${randomBytes(32).toString('base64')}`
Object.assign(env, {
  APP_ENV: 'production',
  APP_DEBUG: 'false',
  INERTIA_SSR: 'true',
  SESSION_DRIVER: 'memory',
  CACHE_STORE: 'memory',
  QUEUE_CONNECTION: 'sync',
})

const hot = await stat('public/hot').catch((error) => {
  if (error.code !== 'ENOENT') throw error
})
if (hot) throw new Error('Stop Vite and remove public/hot before exporting')

let active
let interrupted = false
for (const signal of ['SIGINT', 'SIGTERM']) {
  process.on(signal, () => {
    interrupted = true
    active?.kill(signal)
  })
}
async function run(command, args) {
  if (interrupted) throw new Error('Export interrupted')
  active = spawn(command, args, { stdio: 'inherit' })
  const [code] = await once(active, 'exit')
  active = undefined
  if (code !== 0) throw new Error(`${command} failed (${code})`)
}

await run('npm', ['run', 'build:ssr'])
await access('public/build/manifest.json')
await access('bootstrap/ssr/app.js')
const probe = createServer().listen(13714, '127.0.0.1')
await once(probe, 'listening')
probe.close()
await once(probe, 'close')
const renderer = spawn(process.execPath, ['bootstrap/ssr/app.js'], { stdio: 'inherit' })
const stopped = once(renderer, 'exit')
const running = () => renderer.exitCode === null && renderer.signalCode === null
try {
  const deadline = Date.now() + 15000
  for (;;) {
    if (interrupted || !running() || Date.now() > deadline) throw new Error('SSR startup failed')
    try {
      const res = await fetch('http://127.0.0.1:13714/health', { signal: AbortSignal.timeout(500) })
      if (res.ok && (await res.json()).status === 'OK') break
    } catch {
      /* Not listening yet. */
    }
    await delay(100)
  }
  const [command, ...args] = process.argv.slice(2)
  if (command && !command.startsWith('-')) {
    await run(command, args)
  } else {
    await run('cargo', ['run', '--locked', ...process.argv.slice(2), '--', 'russet:build'])
  }
} finally {
  if (running()) {
    renderer.kill()
    const timer = setTimeout(() => renderer.kill('SIGKILL'), 5000)
    await stopped
    clearTimeout(timer)
  }
}
