// Writes what ESLint reports for a list of files with the testing-library rules of the React preset, for
// comparison with `nitpicker-engine typescript-lint --files <list> --rules <the same rules>`.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/typescript-lint-expected.mts <list> <out.json> [rules] [options]
// With `rules`, a comma-separated list of rules of nitpicker's own ESLint plugin, those are reported instead.
// With `options`, a JSON object from rule name to its options array, those rules run with those options.
// With NITPICKER_PARITY_FIXES=1, each row also carries the fix and suggestions ESLint gives, in the cells the engine
// writes after the conditions: `[start, end, text]` and `[[messageId, [start, end, text], data]]`.
// With NITPICKER_PARITY_GLOBALS, a comma-separated list of `globals` package sets, those globals are configured.
// Each line of the list is the path to read, a tab, and the path to report.
import { readFileSync, writeFileSync } from 'node:fs';
import * as parser from '@typescript-eslint/parser';
import { type ESLint, Linter, type Rule } from 'eslint';
import { isRuleModule } from '../../shared/values/readers.mts';
import globals from 'globals';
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

const [list, out, own, ruleOptions = '{}'] = process.argv.slice(2);
const options: Record<string, unknown[]> = JSON.parse(ruleOptions);
if (list === undefined || out === undefined) {
  throw new Error('usage: typescript-lint-expected.mts <list> <out.json>');
}
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'));
const ownNames = own?.split(',') ?? [];
const directoryRules: Record<string, unknown> =
  own === undefined
    ? {}
    : await (
        await import('../../languages/typescript/preset/eslint-plugin/plugin-rules.mts')
      ).ruleModulesNamed(ownNames);
function ownRule(name: string): Rule.RuleModule {
  const rule = directoryRules[name];
  if (!isRuleModule(rule)) {
    throw new TypeError(`${name} is not an ESLint rule module`);
  }
  return rule;
}
const plugins: Record<string, ESLint.Plugin> =
  own === undefined
    ? { 'testing-library': testingLibrary }
    : {
        nitpicker: {
          rules: Object.fromEntries(ownNames.map((name) => [name, ownRule(name)])),
        },
      };
const enabled =
  own === undefined
    ? ruleNames.map((name) => `testing-library/${name}`)
    : ownNames.map((name) => `nitpicker/${name}`);
const configuredGlobals = Object.assign(
  {},
  ...(process.env['NITPICKER_PARITY_GLOBALS']?.split(',') ?? []).map(
    (name) => globals[name as keyof typeof globals],
  ),
);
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
          globals: configuredGlobals,
          parserOptions: { ecmaFeatures: { jsx: true } },
        },
        linterOptions: { noInlineConfig: true },
        plugins,
        settings: { 'testing-library/utils-module': 'test-utils' },
        rules: Object.fromEntries(
          enabled.map((name) => [
            name,
            ['error', ...(options[name.replace('nitpicker/', '')] ?? [])],
          ]),
        ),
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
