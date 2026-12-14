import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import inertia from '@inertiajs/vite'
import laravel from 'laravel-vite-plugin'

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [laravel({ input: 'resources/js/app.tsx' }), inertia(), react()],
  ssr: isSsrBuild ? { noExternal: true } : undefined,
}))
