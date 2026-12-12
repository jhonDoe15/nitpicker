import type { Route, Shape } from './store';
export function collect(error: unknown, seen = new Set<unknown>()): string[] { if (!(error instanceof Error) || seen.has(error)) return []; seen.add(error); return [error.message, ...collect(error.cause, seen)]; }
