import type { HttpClient, Page } from '@inertiajs/core'
export function staticOptions(id?: string): { page?: Page; http?: HttpClient }
/** @deprecated Use ...staticOptions() so direct visits also retain query parameters. */
export function staticClient(): HttpClient | undefined
export function published(base: string, path: string): string

/**
 * Use on both static and live Inertia pages when they share a single application
 * and origin. Explicitly opt in live route roots; all other GET routes use
 * pre-rendered navigation JSON and fall back to document visits on failure.
 *
 * Invoke before createInertiaApp installs its HTTP adapter.
 */
export function hybridOptions(options?: {
  id?: string
  /** Published site mount, with leading and trailing slash (e.g. '/demo/'). */
  base?: string
  /** Unprefixed Laravel application paths handled by the live Inertia server. */
  livePaths?: string[]
}): { page?: Page; http?: HttpClient }
