import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Linter } from 'eslint';
import tseslint from 'typescript-eslint';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { rule } from '../copied-constants/no-copied-constant.mts';
import { ruleModule } from '../../test-support/rule-tester.mts';
import { writeProjectFiles } from '../../../test-support/temporary-projects.mts';

const FILES = {
  'src/names.ts':
    "export const REGION = 'eu-west-1';\nexport const ALIASED = './src/names';\nexport const LIMIT = 50;",
};

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-copied-literals-'));

beforeAll(() => {
  writeProjectFiles(root, FILES);
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function reportedLines(code: string): number[] {
  const config: Linter.Config = {
    files: ['**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    plugins: { local: { rules: { rule: ruleModule(rule) } } },
    rules: { 'local/rule': 'error' },
  };
  const filename = path.join(root, 'test/names.test.ts');
  const text = `import * as names from '../src/names';\n${code}`;
  return new Linter({ cwd: root }).verify(text, config, { filename }).map(({ line }) => line);
}

describe('no-copied-constant literal positions', () => {
  it.each([
    "function f() { 'eu-west-1'; }",
    "export * from 'eu-west-1';",
    "export { a } from 'eu-west-1';",
    "import('eu-west-1');",
    "import x from 'm' with { type: 'eu-west-1' };",
    "enum Region { Europe = 'eu-west-1' }",
    "import x = require('eu-west-1');",
    "const o = { 'eu-west-1': 1 };",
    "class C { 'eu-west-1' = 1; }",
    "class C { 'eu-west-1'() {} }",
    "vi.mock('./src/names');",
    "require('./src/names');",
    "context('eu-west-1', () => {});",
    'expect(tag`eu-west-${1}`).toBe(1);',
    'expect(String.raw`\\u`).toBe(1);',
    'expect(flag).toBe(true);',
  ])('does not report %s', (code) => {
    expect(reportedLines(code)).toEqual([]);
  });

  it.each([
    'expect(a).toBe(`eu-west-1`);',
    "const o = { ['eu-west-1']: 1 };",
    "const o = { key: 'eu-west-1' };",
    "run(first, 'eu-west-1');",
    "call?.('eu-west-1');",
    "const region = () => 'eu-west-1';",
    "names.other(50), expect('eu-west-1');",
  ])('reports the copy in %s', (code) => {
    expect(reportedLines(code).slice(0, 1)).toEqual([2]);
  });
});
