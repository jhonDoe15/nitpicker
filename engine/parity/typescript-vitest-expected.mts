// Writes what @vitest/eslint-plugin reports for the files of a folder with the six rules the engine ports, given the
// options nitpicker's preset gives them, for comparison with `nitpicker-engine typescript-lint` on the same files.
// Usage: node engine/parity/typescript-vitest-expected.mts <fixture folder> <out.json>
// Rows are [file, rule, line, column, message, endLine, endColumn] with ESLint's one-based columns in UTF-16 units.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import vitest from '@vitest/eslint-plugin';
import { Linter } from 'eslint';

const VITEST_OPTIONS: Record<string, unknown[]> = {
  'vitest/expect-expect': [{ assertFunctionNames: ['expect', 'assert', 'expectTypeOf', 'assertType'] }],
  'vitest/no-conditional-expect': [],
  'vitest/no-conditional-in-test': [],
  'vitest/no-identical-title': [],
  'vitest/valid-expect': [{ maxArgs: 2 }],
  'vitest/no-focused-tests': [{ fixable: true }],
};

const [folder, out] = process.argv.slice(2);
if (folder === undefined || out === undefined) {
  throw new Error('usage: typescript-vitest-expected.mts <fixture folder> <out.json>');
}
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
          globals: vitest.configs.env.languageOptions.globals,
        },
        linterOptions: { noInlineConfig: true },
        plugins: { vitest },
        rules: Object.fromEntries(
          Object.entries(VITEST_OPTIONS).map(([rule, options]) => [rule, ['error', ...options]]),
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
