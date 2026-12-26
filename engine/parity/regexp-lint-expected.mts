// Writes what ESLint reports for a list of files with the eslint-plugin-regexp rules the engine runs, for comparison
// with `nitpicker-engine typescript-lint --files <list> --rules <the same rules>`. Rules run with the
// options the preset gives them, and with no TypeScript services, as oxlint's plugin host runs them.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/regexp-lint-expected.mts <list> <out.json> <rules> [globals]
// `rules` is a comma-separated list of plugin rule names; `globals`, a comma-separated list of globals to declare
// beside the built-in ones, as `regexp/globals` declares them to the engine.
// Each line of the list is the path to read, a tab, and the path to report.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import regexp from 'eslint-plugin-regexp';

const [list, out, rules, extra = ''] = process.argv.slice(2);
if (list === undefined || out === undefined || rules === undefined) {
  throw new Error('usage: regexp-lint-expected.mts <list> <out.json> <rules> [globals]');
}
const PRESET_OPTIONS = new Map([['regexp/no-useless-flag', { ignore: ['i', 'm', 's'] }]]);
const enabled: Linter.RulesRecord = Object.fromEntries(
  rules.split(',').map((name) => {
    const options = PRESET_OPTIONS.get(name);
    return [name, options === undefined ? 'error' : ['error', options]] as const;
  }),
);
const untyped = {
  ...parser,
  parseForESLint: (code: string, options: unknown) => ({
    ...parser.parseForESLint(code, options as parser.ParserOptions),
    services: {},
  }),
};
const globals = Object.fromEntries(
  extra
    .split(',')
    .filter((name) => name !== '')
    .map((name) => [name, 'readonly' as const]),
);
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'));
const linter = new Linter();
const rows = [];
function verified(file: string): Linter.LintMessage[] | string {
  try {
    return linter.verify(
      readFileSync(file, 'utf8'),
      [
        {
          files: ['**/*.ts', '**/*.tsx', '**/*.js', '**/*.jsx', '**/*.mjs', '**/*.cjs'],
          languageOptions: { parser: untyped, sourceType: 'module', globals },
          linterOptions: { noInlineConfig: true },
          plugins: { regexp },
          rules: enabled,
        },
      ],
      { filename: path.basename(file) },
    );
  } catch (error) {
    return String(error);
  }
}
for (const [file = '', display = file] of files) {
  const messages = verified(file);
  if (typeof messages === 'string') {
    rows.push([display, '!crash', 1, 1, messages]);
    continue;
  }
  for (const message of messages) {
    const ends = message.endLine === undefined ? [] : [message.endLine, message.endColumn];
    rows.push([display, message.ruleId, message.line, message.column, message.message, ...ends]);
  }
}
writeFileSync(out, JSON.stringify(rows.toSorted(), undefined, 1));
