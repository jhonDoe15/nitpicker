import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-unguarded-json-parse.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-imported-wrappers-'));
const source = path.join(root, 'src');
mkdirSync(source, { recursive: true });
afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const FILES: Readonly<Record<string, string>> = {
  'attempt.ts': [
    'log();',
    'export const [first] = [];',
    'export const LIMIT = 3;',
    'export const attempt = (run) => { try { return run(); } catch { return undefined; } };',
    'export const loud = function (run) { return run(); };',
  ].join('\n'),
  'forward.ts': [
    "import * as all from './attempt';",
    "import { loud, attempt as quiet } from './attempt';",
    'log();',
    'export function valueOr(run) { return quiet(run); }',
    'export function shout(run) { return loud(run); }',
    'export function lost(run) { return unknown(run); }',
  ].join('\n'),
};
for (const [name, text] of Object.entries(FILES)) {
  writeFileSync(path.join(source, name), text);
}

const filename = path.join(source, 'load.ts');

function load(imported: string, wrapper: string): string {
  const parse = 'JSON.parse(readFileSync(file, "utf8"))';
  return `${imported} export function load(file: string) { return ${wrapper}(() => ${parse}); }`;
}

typescriptRuleTester().run('no-unguarded-json-parse guarded by an imported wrapper', rule, {
  valid: [
    load("import { attempt } from './attempt';", 'attempt'),
    load("import { attempt as safely } from './attempt';", 'safely'),
    load("import { valueOr } from './forward';", 'valueOr'),
    load("import { 'attempt' as safely } from './attempt';", 'safely'),
  ].map((code) => ({ code, filename })),
  invalid: [
    load("import { loud } from './attempt';", 'loud'),
    load("import { shout } from './forward';", 'shout'),
    load("import { lost } from './forward';", 'lost'),
    load("import { LIMIT } from './attempt';", 'LIMIT'),
    load("import { attempt } from './missing';", 'attempt'),
    load("import { attempt } from 'node:test';", 'attempt'),
    load("import attempt from './attempt';", 'attempt'),
    load("import * as all from './attempt';", 'all.attempt'),
  ].map((code) => ({ code, filename, errors: [{ messageId: 'unguarded' }] })),
});
