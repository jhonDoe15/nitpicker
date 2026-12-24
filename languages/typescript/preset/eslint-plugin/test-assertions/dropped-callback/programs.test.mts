import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Linter } from 'eslint';
import ts from 'typescript';
import { parser as typescriptParser } from 'typescript-eslint';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { ruleModule } from '../../test-support/rule-tester.mts';
import { rule } from './no-dropped-test-callback.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-dropped-program-')));
const file = path.join(root, 'src/check.test.ts');

beforeAll(() => {
  mkdirSync(path.join(root, 'src'));
  writeFileSync(file, 'declare function check(count: number): () => void;\ncheck(1);\n');
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('no-dropped-test-callback with a program built without a tsconfig', () => {
  it('resolves declarations against the current directory of the program', () => {
    const host = ts.createCompilerHost({});
    host.getCurrentDirectory = () => root;
    const program = ts.createProgram([file], { noLib: true, types: [] }, host);
    const config: Linter.Config = {
      files: ['**/*.ts'],
      languageOptions: { parser: typescriptParser, parserOptions: { programs: [program] } },
      plugins: { local: { rules: { rule: ruleModule(rule) } } },
      rules: { 'local/rule': 'error' },
    };
    const code = program.getSourceFile(file)?.text ?? '';
    const messages = new Linter({ cwd: root }).verify(code, config, { filename: file });

    expect(messages.map(({ line, messageId }) => [line, messageId])).toEqual([[2, 'dropped']]);
  });
});
