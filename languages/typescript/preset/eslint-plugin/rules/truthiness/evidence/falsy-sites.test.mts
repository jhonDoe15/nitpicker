import { afterAll, expect, it } from 'vitest';
import { typedCases, type CaseError } from '../../../test-support/typed-cases.mts';
import { rule } from '../no-presence-truthiness.mts';
import { ts } from '../../typed/typescript-views.mts';
import { isSetToFalsy } from './falsy-sites.mts';

const { tester, cleanup, typed } = typedCases('nitpicker-falsy-sites-');
afterAll(cleanup);

const ASSIGNED =
  '`""`, `0` or `false` is assigned or passed for it elsewhere in the project or its tests';

function assigned(messageId: string, data: Record<string, string>): CaseError {
  return { messageId, data: { ...data, evidence: ASSIGNED } };
}

const used = 'export function f(title: string | undefined) { return title ? title.trim() : "?"; }';

tester.run('no-presence-truthiness falsy write sites', rule, {
  valid: [
    'export function g(key: string) { return { [key]: "" }; } type O = { n?: string }; export function f(o: O) { return o.n ? o.n.trim() : "?"; }',
    `${used} export const r = f("a");`,
    'export function f(count: number | undefined) { return count ? count : 1; } f(5);',
    `${used} export const r = missing("");`,
    'type O = { n?: string }; export const s: O = { n: "a" }; export function f(o: O) { return o.n ? o.n.trim() : "?"; }',
    'export const s = { n: "" }; type O = { n?: string }; export function f(o: O) { return o.n ? o.n.trim() : "?"; }',
    'export class Box { constructor(public n?: string) {} } export const b = new Box; export function f(o: Box) { return o.n ? o.n.trim() : "?"; }',
    'type O = { n?: string }; export function g(list: string[]) { list[0] = ""; } export function f(o: O) { return o.n ? o.n.trim() : "?"; }',
    'export function f(x: string | undefined) { return x || x; } export const r = [1, 2].filter((v) => { log(v); });',
    'declare function log(v: number): void; export const r = [1, 2].filter((v) => { log(v); });',
    'declare const box: { filter(run: string): number[] }; export const r = box.filter("x");',
    'export function f(x: string | undefined, y: boolean) { while (y) if (!x) return 0; return 1; } f("", true);',
    'export function f(x: string | undefined) { return x ?? x?.length; } f("");',
    'export function f(x: string | undefined) { return x && 1; } f("");',
    'export function f(x: (string | undefined)[]) { return x.filter((v) => -Number(v)); }',
    'export function f(x: (string | undefined)[]) { return x.filter((v) => !v); }',
    'export function f(x: (string | undefined)[], keep: (v?: string) => boolean) { return x.filter(keep); }',
    'declare const box: { filter(run: unknown): number[] }; export const r = box.filter(Boolean);',
  ].map((code) => typed(code)),
  invalid: [
    typed(
      'type O = { n?: string }; export const s: O = { "n": "" }; export function f(o: O) { return o.n ? o.n.trim() : "?"; }',
      [assigned('presence', { value: 'o.n' })],
    ),
    typed('export function f(x: ("" | "a" | undefined)[]) { return x.filter((v) => !!v); }', [
      {
        messageId: 'filter',
        data: {
          predicate: '(v) => !!v',
          evidence: 'its type names `""` or `false` as a valid value',
        },
      },
    ]),
    typed(
      'type O = { n?: string }; export function g(o: O) { o.n = ""; } export function f(o: O) { return o.n ? o.n.trim() : "?"; }',
      [assigned('presence', { value: 'o.n' })],
    ),
    typed(`${used} export const r = f(\`\`);`, [assigned('presence', { value: 'title' })]),
  ],
});

it('finds no falsy value for a symbol that is not known', () => {
  const program = ts.createProgram([], {});
  expect(isSetToFalsy(program, undefined)).toBe(false);
});
