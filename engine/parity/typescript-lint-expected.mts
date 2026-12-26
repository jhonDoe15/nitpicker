// Writes what ESLint reports for a list of files with the testing-library rules of the React preset, for
// comparison with `nitpicker-engine typescript-lint --files <list> --rules <the same rules>`.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/typescript-lint-expected.mts <list> <out.json>
// With NITPICKER_PARITY_FIXES=1, each row also carries the fix and suggestions ESLint gives, in the cells the engine
// writes after the conditions: `[start, end, text]` and `[[messageId, [start, end, text], data]]`.
// Each line of the list is the path to read, a tab, and the path to report.
import { readFileSync, writeFileSync } from 'node:fs';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import testingLibrary from 'eslint-plugin-testing-library';

const ruleNames = [
  'await-async-events',
  'await-async-queries',
  'await-async-utils',
  'no-debugging-utils',
  'no-global-regexp-flag-in-query',
  'no-manual-cleanup',
  'no-node-access',
  'no-test-id-queries',
  'no-unnecessary-act',
  'no-wait-for-side-effects',
  'no-wait-for-snapshot',
  'prefer-presence-queries',
  'prefer-screen-queries',
  'prefer-user-event',
  'prefer-user-event-setup',
];

const [list, out] = process.argv.slice(2);
if (list === undefined || out === undefined) {
  throw new Error('usage: typescript-lint-expected.mts <list> <out.json>');
}
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'));
const withFixes = process.env['NITPICKER_PARITY_FIXES'] === '1';
const editCell = (edit: Linter.LintMessage['fix']) =>
  edit === undefined ? null : [edit.range[0], edit.range[1], edit.text];
function fixCells(row: unknown[], message: Linter.LintMessage): unknown[] {
  const suggest = (message.suggestions ?? []).map((suggestion) => [
    suggestion.messageId,
    editCell(suggestion.fix),
    'data' in suggestion ? suggestion.data : null,
  ]);
  const cells = [...row.slice(5), null, null].slice(0, 2);
  const all = [
    ...row.slice(0, 5),
    ...cells,
    null,
    editCell(message.fix),
    suggest.length === 0 ? null : suggest,
  ];
  while (all.length > 0 && all.at(-1) === null) {
    all.pop();
  }
  return all;
}
const linter = new Linter();
const rows = [];
for (const [file = '', display = file] of files) {
  const messages = linter.verify(
    readFileSync(file, 'utf8'),
    [
      {
        files: ['**/*.ts', '**/*.tsx', '**/*.js', '**/*.jsx'],
        languageOptions: {
          parser,
          sourceType: 'module',
          parserOptions: { ecmaFeatures: { jsx: true } },
        },
        linterOptions: { noInlineConfig: true },
        plugins: { 'testing-library': testingLibrary },
        settings: { 'testing-library/utils-module': 'test-utils' },
        rules: Object.fromEntries(ruleNames.map((name) => [`testing-library/${name}`, 'error'])),
      },
    ],
    { filename: file },
  );
  for (const message of messages) {
    const ends = message.endLine === undefined ? [] : [message.endLine, message.endColumn];
    const row = [display, message.ruleId, message.line, message.column, message.message, ...ends];
    rows.push(withFixes ? fixCells(row, message) : row);
  }
}
writeFileSync(out, JSON.stringify(rows.toSorted(), undefined, 1));
