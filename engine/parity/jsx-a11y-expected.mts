// Writes what ESLint reports for a list of files with the eslint-plugin-jsx-a11y-x rules the engine runs, with the
// options the React preset gives them and no `jsx-a11y-x` settings, for comparison with
// `nitpicker-engine typescript-lint --files <list> --rules <the same rules>`.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/jsx-a11y-expected.mts <list> <out.json> <rules>
// `rules` is a comma-separated list of `jsx-a11y/<name>` ids. Each line of the list is the path to read, a tab, and
// the path to report. A row with suggestions carries them as the engine writes them: two empty places, then
// [messageId, [start, end, text], data] for each.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import accessibility from 'eslint-plugin-jsx-a11y-x';
import { accessibilityRuleOptions } from '../../languages/typescript/preset/eslint-config/react/react-plugins.mts';

const [list, out, rules] = process.argv.slice(2);
if (list === undefined || out === undefined || rules === undefined) {
  throw new Error('usage: jsx-a11y-expected.mts <list> <out.json> <rules>');
}
const presetOptions: Record<string, readonly unknown[]> = accessibilityRuleOptions;
const enabled: Linter.RulesRecord = Object.fromEntries(
  rules
    .split(',')
    .map((name): [string, Linter.RuleEntry] => [
      name,
      ['error', ...(presetOptions[name] ?? []).slice(1)],
    ]),
);
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'));
const linter = new Linter();
const rows: unknown[][] = [];
function verified(file: string): Linter.LintMessage[] | string {
  try {
    return linter.verify(
      readFileSync(file, 'utf8'),
      [
        {
          files: ['**/*.ts', '**/*.tsx', '**/*.js', '**/*.jsx', '**/*.mjs', '**/*.cjs'],
          languageOptions: {
            parser,
            sourceType: 'module',
            parserOptions: { ecmaFeatures: { jsx: true } },
          },
          linterOptions: { noInlineConfig: true },
          plugins: { 'jsx-a11y': accessibility },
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
    const row: unknown[] = [
      display,
      message.ruleId,
      message.line,
      message.column,
      message.message,
      ...ends,
    ];
    const offered = (message.suggestions ?? []).map((suggestion) => [
      suggestion.messageId,
      [suggestion.fix.range[0], suggestion.fix.range[1], suggestion.fix.text],
      'data' in suggestion ? suggestion.data : null,
    ]);
    rows.push(offered.length === 0 ? row : [...row, null, null, offered]);
  }
}
writeFileSync(out, JSON.stringify(rows.toSorted(), undefined, 1));
