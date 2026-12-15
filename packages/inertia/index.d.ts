import type { HttpClient, Page } from '@inertiajs/core'
export function staticOptions(id?: string): { page?: Page; http?: HttpClient }
/** @deprecated Use ...staticOptions() so direct visits also retain query parameters. */
export function staticClient(): HttpClient | undefined
export function published(base: string, path: string): string
