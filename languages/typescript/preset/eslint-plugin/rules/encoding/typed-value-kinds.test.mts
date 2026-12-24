import { afterAll } from 'vitest';
import { typedCases } from '../../test-support/typed-cases.mts';
import { rule as btoaRule } from './no-btoa-on-runtime-text.mts';
import { rule as headerRule } from './no-non-latin1-header-value.mts';

const { tester, cleanup, typed } = typedCases('nitpicker-value-kinds-', { lib: ['ES2022', 'DOM'] });
afterAll(cleanup);

const HEADER = 'declare const res: { setHeader(name: string, value: unknown): void };\n';

function quiet(params: string, value: string) {
  return typed(`${HEADER}export function f(${params}) { res.setHeader("x-path", ${value}); }`);
}

function flagged(params: string, value: string) {
  return { ...quiet(params, value), errors: [{ messageId: 'encodeHeader' }] };
}

tester.run('no-non-latin1-header-value with types', headerRule, {
  valid: [
    quiet('filename: "a.txt" | "b.txt"', 'filename'),
    quiet('filename: "a.txt"', 'filename'),
    quiet('username: number', 'username'),
    quiet('username: number | boolean', 'username'),
  ],
  invalid: [
    flagged('filename: string', 'filename'),
    flagged('filename: string | number', 'filename'),
    flagged('filename: unknown', 'filename'),
  ],
});

tester.run('no-btoa-on-runtime-text with types', btoaRule, {
  valid: [
    typed('export function f(count: number) { return btoa(count as never); }'),
    typed('export function f(name: "a" | "b") { return btoa(name); }'),
  ],
  invalid: [
    {
      ...typed('export function f(name: string) { return btoa(name); }'),
      errors: [{ messageId: 'utf8First' }],
    },
  ],
});
