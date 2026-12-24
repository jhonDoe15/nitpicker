import { ESLint, Linter } from 'eslint';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import tseslint from 'typescript-eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { rule } from './no-mutating-method-in-domain.mts';
import { ruleModule } from '../../test-support/rule-tester.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-domain-mutation-'));
const domain = 'src/main/features/greeting/domain';

const typed = new ESLint({
  cwd: root,
  overrideConfigFile: true,
  overrideConfig: [
    {
      files: ['**/*.cjs'],
      languageOptions: {
        parser: tseslint.parser,
        sourceType: 'commonjs',
        parserOptions: {
          projectService: { allowDefaultProject: [`${domain}/*.cjs`] },
          tsconfigRootDir: root,
        },
      },
      plugins: { nitpicker: { rules: { 'no-mutating-method-in-domain': ruleModule(rule) } } },
      rules: { 'nitpicker/no-mutating-method-in-domain': 'error' },
    },
  ],
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('no-mutating-method-in-domain', () => {
  it('reads a method whose declaration has no parent node without crashing', async () => {
    mkdirSync(path.join(root, domain), { recursive: true });
    const file = path.join(root, domain, 'initials.cjs');
    const code = [
      "const { basename } = require('node:path');",
      'function initials(name) {',
      '  return basename(name).slice(0, 1).toUpperCase();',
      '}',
      'module.exports = { initials };',
      '',
    ].join('\n');
    writeFileSync(file, code);

    const [result] = await typed.lintFiles([file]);

    expect(result?.messages).toEqual([]);
  });

  it('names the same owner whatever order the union of the receiver has', async () => {
    mkdirSync(path.join(root, domain), { recursive: true });
    const file = path.join(root, domain, 'keys.cjs');
    const code = [
      '/** @param {Set<string> | Map<string, number>} keys */',
      'function drop(keys) {',
      "  keys.delete('a');",
      '}',
      'module.exports = { drop };',
      '',
    ].join('\n');
    writeFileSync(file, code);

    const [result] = await typed.lintFiles([file]);

    expect(result?.messages.map(({ message }) => message.split(' changes')[0])).toEqual([
      'domain/ code does not mutate values, and Map.delete',
    ]);
  });
  it('leaves array mutators the syntax check reports and reports the other forms', async () => {
    mkdirSync(path.join(root, domain), { recursive: true });
    const file = path.join(root, domain, 'calls.cjs');
    const code = [
      'const xs = [1, 2];',
      'const when = new Date(0);',
      'const bytes = new Uint8Array(2);',
      "const key = process.argv[2] ?? 'a';",
      'xs.push(3);',
      'xs.push.call(xs, 4);',
      'xs.push.apply(xs, [5]);',
      "xs.push['call'](xs, 6);",
      'xs.push.call;',
      'xs.push.name;',
      'xs[key](7);',
      "xs['push'](8);",
      'const read = xs.push;',
      'console.log(xs.push);',
      'when.setFullYear(2020);',
      'bytes.set([1]);',
      'module.exports = { xs, read };',
      '',
    ].join('\n');
    writeFileSync(file, code);

    const [result] = await typed.lintFiles([file]);

    const found = result?.messages.map(({ line, message }) => {
      return `${String(line)} ${String(message.split(' changes')[0]?.split(' and ')[1])}`;
    });
    expect(found).toEqual([
      '8 Array.push',
      '9 Array.push',
      '10 Array.push',
      '12 Array.push',
      '13 Array.push',
      '14 Array.push',
      '15 Date.setFullYear',
      '16 Uint8Array.set',
    ]);
  });

  it('says type information is missing instead of staying silent', () => {
    const config: Linter.Config = {
      plugins: { nitpicker: { rules: { 'no-mutating-method-in-domain': ruleModule(rule) } } },
      rules: { 'nitpicker/no-mutating-method-in-domain': 'error' },
    };

    expect(() => new Linter().verify('list.push(1);', config)).toThrow(
      'no-mutating-method-in-domain needs type information (parserOptions.projectService)',
    );
  });
});
