import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-package-lookup-per-item.mts';

const tester = typescriptRuleTester();

const LOOKUP = (lookup: string) => ({ messageId: 'repeatedLookup', data: { lookup } });
const HEAD = "import { createRequire } from 'node:module';\n";

tester.run('no-package-lookup-per-item', rule, {
  valid: [
    `${HEAD}export function load() { return createRequire(import.meta.url)('typescript'); }`,
    `${HEAD}const api = createRequire(import.meta.url)('typescript');\nexport function names(files: string[]) { return files.map((file) => api.name(file)); }`,
    `${HEAD}const loaded = new Map<string, unknown>();\nfunction typescript() { const known = loaded.get('api'); if (known !== undefined) return known; const found = createRequire(import.meta.url)('typescript'); loaded.set('api', found); return found; }\nexport function names(files: string[]) { return files.map((file) => String(typescript()) + file); }`,
    `${HEAD}let api: unknown;\nfunction typescript() { api ??= createRequire(import.meta.url)('typescript'); return api; }\nexport function names(files: string[]) { return files.map((file) => String(typescript()) + file); }`,
    `${HEAD}export function names(files: string[]) { return files.map((file) => createRequire(file).resolve('typescript')); }`,
    `export function names(files: string[]) { return files.map((file) => import.meta.resolve(file)); }`,
    `export function names(files: string[]) { return files.map((file) => require.resolve(file)); }`,
    `export function one() { return require.resolve('typescript/package.json'); }`,
    `export function names(files: string[]) { const root = require.resolve('typescript/package.json'); return files.map((file) => root + file); }`,
    `declare function resolve(name: string): string;\nexport function names(files: string[]) { return files.map(() => resolve('typescript')); }`,
  ],
  invalid: [
    {
      code: `${HEAD}function typescript() { return createRequire(import.meta.url)('typescript'); }\nexport function names(files: string[]) { return files.map((file) => String(typescript()) + file); }`,
      errors: [LOOKUP('createRequire')],
    },
    {
      code: `${HEAD}export function names(files: string[]) { const out: string[] = []; for (const file of files) { out.push(createRequire(import.meta.url).resolve('typescript/package.json') + file); } return out; }`,
      errors: [LOOKUP('createRequire(import.meta.url).resolve')],
    },
    {
      code: `export function names(files: string[]) { return files.map((file) => require.resolve('typescript/package.json') + file); }`,
      errors: [LOOKUP('require.resolve')],
    },
    {
      code: `const PACKAGE = 'typescript/package.json';\nexport function names(files: string[]) { return files.map((file) => import.meta.resolve(PACKAGE) + file); }`,
      errors: [LOOKUP('import.meta.resolve')],
    },
    {
      code: `import { findPackageJSON } from 'node:module';\nfunction manifest() { return findPackageJSON('typescript', import.meta.url); }\nexport function names(files: string[]) { return files.flatMap((file) => [manifest(), file]); }`,
      errors: [LOOKUP('findPackageJSON')],
    },
    {
      code: `${HEAD}const cache: { api?: unknown } = {};\nfunction typescript() { cache.api = createRequire(import.meta.url)('typescript'); return cache.api; }\nexport function names(files: string[]) { return files.map((file) => String(typescript()) + file); }`,
      errors: [LOOKUP('createRequire')],
    },
  ],
});
