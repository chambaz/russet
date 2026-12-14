import type { HttpClient } from '@inertiajs/core'
export function staticClient(): HttpClient | undefined
export function published(base: string, path: string): string
