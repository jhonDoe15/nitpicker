import { cases, reported, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-handwritten-boundary-guard.mts';

const tester = typescriptRuleTester();

const PREDICATES = 'no-handwritten-boundary-guard type predicates';

tester.run(PREDICATES, rule, {
  valid: cases([
    'function isUser(value: Record): value is User { return true; }',
    'function isUser(value: { readonly id: string }): value is User { return true; }',
    'function isUser(value = 1): value is User { return true; }',
    'class Node { isLeaf(): this is Leaf { return true; } }',
  ]),
  invalid: reported('typePredicate', [
    'function isUser(value: {}): value is User { return true; }',
    'function isUser(value: Record<string, unknown>): value is User { return true; }',
  ]),
});

tester.run('no-handwritten-boundary-guard hand narrowing', rule, {
  valid: cases([
    "import data from './data'; export const isObject = typeof data === 'object';",
    "function f() {} export const isObject = typeof f === 'object';",
    "export const isObject = typeof missing === 'object';",
    'function f(value: unknown, key: string) { return key in value; }',
  ]),
  invalid: reported('inlineNarrowing', [
    "function f(value: unknown) { return typeof value === 'object'; }",
  ]),
});

tester.run('no-handwritten-boundary-guard overload casts', rule, {
  valid: cases(['export function f(a: string): unknown { return a; } export { b };']),
  invalid: reported('overloadCast', [
    'export { b }; export function f(a: string): string; export function f(a: any): any { return a; }',
  ]),
});

tester.run('no-handwritten-boundary-guard parsed JSON', rule, {
  valid: cases(['const value = JSON.stringify(input);']),
  invalid: [
    ...reported('unparsedJson', ['const value = JSON.parse(text);']),
    ...reported('jsonCopy', ['const value = JSON.parse(JSON.stringify(input));']),
  ],
});
