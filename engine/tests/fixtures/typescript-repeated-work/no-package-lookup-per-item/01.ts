import { createRequire } from 'node:module';
export function load() { return createRequire(import.meta.url)('typescript'); }