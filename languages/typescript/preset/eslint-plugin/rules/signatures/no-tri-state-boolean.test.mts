import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-tri-state-boolean.mts';

const tester = typescriptRuleTester();

function flagged(code: string, name: string, options?: unknown[]) {
  return {
    code,
    ...(options === undefined ? {} : { options }),
    errors: [{ messageId: 'triStateBoolean', data: { name } }],
  };
}

tester.run('no-tri-state-boolean', rule, {
  valid: [
    'export function run(force: boolean) { return force; }',
    'export function run(force = false) { return force; }',
    'export function run(force: boolean, name?: string) { return [force, name]; }',
    'export function run(value: string | undefined) { return value; }',
    'export function run(value: boolean | string) { return value; }',
    'export function run(value: boolean | string | undefined) { return value; }',
    'export function run(): boolean { return true; }',
    'export function run(): Promise<boolean> { return Promise.resolve(true); }',
    'export type ButtonProps = { disabled?: boolean };',
    'export type ButtonProps = { label: string } & { disabled?: boolean };',
    'export type Options = { force: boolean };',
    'export function run() { const found: boolean | undefined = undefined; return found; }',
    'export class Check { override isOn(): boolean | undefined { return undefined; } }',
    'export type Mode = "on" | "off" | "auto";',
    {
      code: '/** @param {boolean} force */\nexport function run(force) { return force; }',
      options: [{ jsdoc: true }],
    },
    {
      code: '/** @param {boolean|undefined} force */\nexport function run(force) { return force; }',
    },
    {
      code: '/** @param {boolean} [force=false] */\nexport function run(force) { return force; }',
      options: [{ jsdoc: true }],
    },
    {
      code: '/** @param {boolean} [options.verbose] */\nexport function run(options) { return options; }',
      options: [{ jsdoc: true }],
    },
    {
      code: '/** @typedef {object} Options\n * @property {boolean} [verbose] */\n',
      options: [{ jsdoc: true }],
    },
    'export function run(...flags: (boolean | undefined)[]) { return flags; }',
  ],
  invalid: [
    flagged('export type Options = { force?: boolean };', '`force`'),
    flagged('export class Check { [Symbol.iterator]?: boolean; }', '`this member`'),
    flagged('export function run(options: { force?: boolean }) { return options; }', '`force`'),
    flagged('export class Check { enabled?: boolean; }', '`enabled`'),
    flagged('export function run(force: boolean | undefined) { return force; }', '`force`'),
    flagged('export function run(force: undefined | boolean) { return force; }', '`force`'),
    flagged('export function run(force: boolean | null) { return force; }', '`force`'),
    flagged('export function run(force: true | false | undefined) { return force; }', '`force`'),
    flagged('export function run(force?: boolean) { return force; }', '`force`'),
    flagged(
      'export function run(force: boolean | undefined = undefined) { return force; }',
      '`force`',
    ),
    flagged('export const run = (force?: boolean) => force;', '`force`'),
    flagged('export class Check { constructor(private force?: boolean) {} }', '`force`'),
    flagged('export function run(): boolean | undefined { return undefined; }', 'The return value'),
    flagged(
      'export async function run(): Promise<boolean | undefined> { return undefined; }',
      'The return value',
    ),
    flagged('export type Options = { force: boolean | undefined };', '`force`'),
    flagged('export type Options = { force?: boolean | undefined };', '`force`'),
    flagged('export class Check { enabled: boolean | undefined = undefined; }', '`enabled`'),
    flagged(
      'export class Check { isOn(): boolean | undefined { return undefined; } }',
      'The return value',
    ),
    flagged('export type Handler = (force?: boolean) => void;', '`force`'),
    flagged('export declare function run(force?: boolean): void;', '`force`'),
    flagged(
      '/** @param {boolean|undefined} force */\nexport function run(force) { return force; }',
      'This JSDoc type',
      [{ jsdoc: true }],
    ),
    flagged(
      '/** @param {boolean=} force */\nexport function run(force) { return force; }',
      'This JSDoc type',
      [{ jsdoc: true }],
    ),
    flagged(
      '/** @param {boolean} [force] */\nexport function run(force) { return force; }',
      'This JSDoc type',
      [{ jsdoc: true }],
    ),
    flagged(
      '/** @returns {Promise<boolean|undefined>} */\nexport async function run() { return undefined; }',
      'This JSDoc type',
      [{ jsdoc: true }],
    ),
  ],
});
