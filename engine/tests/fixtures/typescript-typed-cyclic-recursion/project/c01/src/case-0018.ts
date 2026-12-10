import type { Route, Shape } from './store';
export function names(error: Error): string[] { const { cause } = error; return cause instanceof Error ? [error.message, ...names(cause)] : []; }
