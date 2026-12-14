// Writes what eslint-plugin-jest reports for the files of a folder with one set of the rules the engine ports, given
// the options nitpicker's preset gives them, for comparison with `nitpicker-engine typescript-lint` on the same files:
// `parity` (the default) for the five parity rules, `tests` for the option-less test rules.
// Usage: node engine/parity/typescript-jest-expected.mts <fixture folder> <out.json> [parity|tests]
// Rows are [file, rule, line, column, message, endLine, endColumn] with ESLint's one-based columns in UTF-16 units.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import jest from 'eslint-plugin-jest';
import globals from 'globals';

const JEST_OPTIONS: Record<string, unknown[]> = {
  'jest/expect-expect': [{ assertFunctionNames: ['expect', 'assert', 'expectTypeOf', 'assertType'] }],
  'jest/no-conditional-expect': [],
  'jest/no-conditional-in-test': [],
  'jest/no-identical-title': [],
  'jest/valid-expect': [],
};

const TEST_OPTIONS: Record<string, unknown[]> = {
  'jest/no-commented-out-tests': [],
  'jest/no-disabled-tests': [],
  'jest/no-focused-tests': [],
  'jest/no-mocks-import': [],
};

const [folder, out, set = 'parity'] = process.argv.slice(2);
if (folder === undefined || out === undefined || (set !== 'parity' && set !== 'tests')) {
  throw new Error('usage: typescript-jest-expected.mts <fixture folder> <out.json> [parity|tests]');
}
const options = set === 'tests' ? TEST_OPTIONS : JEST_OPTIONS;
const linter = new Linter({ cwd: path.resolve(folder) });
const rows: unknown[][] = [];
for (const name of readdirSync(folder).toSorted()) {
  const messages = linter.verify(
    readFileSync(path.join(folder, name), 'utf8'),
    [
      {
        files: ['**/*.ts', '**/*.tsx'],
        languageOptions: {
          parser,
          sourceType: 'module',
          globals: globals.jest,
        },
        linterOptions: { noInlineConfig: true },
        plugins: { jest },
        rules: Object.fromEntries(
          Object.entries(options).map(([rule, options]) => [rule, ['error', ...options]]),
        ),
      },
    ],
    { filename: name },
  );
  for (const message of messages) {
    if (message.ruleId === null) {
      throw new Error(`${name}: ${message.message}`);
    }
    const row = [name, message.ruleId, message.line, message.column, message.message];
    rows.push([...row, message.endLine, message.endColumn]);
  }
}
writeFileSync(out, JSON.stringify(rows.toSorted(), undefined, 1));
