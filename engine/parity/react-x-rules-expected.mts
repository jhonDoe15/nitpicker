// Writes what the React preset's react-x, react-dom and react-web-api rules report for a list of files, without the
// preset's hints, for comparison with
// `nitpicker-engine typescript-lint --files <list> --rules <rules>`.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/react-x-rules-expected.mts <list> <out.json> <rules>
// Each line of the list is the path to read, a tab, and the path to report.
import { readFileSync, writeFileSync } from 'node:fs';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { reactPlugins } from '../../languages/typescript/preset/eslint-config/react/react-plugins.mts';
import {
  reactDomHints,
  reactWebApiHints,
  reactXHints,
} from '../../languages/typescript/preset/eslint-config/react/rules/third-party-rules.mts';

const [list, out, rules] = process.argv.slice(2);
if (list === undefined || out === undefined || rules === undefined) {
  throw new Error('usage: react-x-rules-expected.mts <list> <out.json> <rules>');
}
const hints: Record<string, string> = Object.fromEntries([
  ...Object.entries(reactXHints).map(([name, hint]) => [`react-x/${name}`, hint]),
  ...Object.entries(reactDomHints).map(([name, hint]) => [`react-dom/${name}`, hint]),
  ...Object.entries(reactWebApiHints).map(([name, hint]) => [`react-web-api/${name}`, hint]),
]);
const linter = new Linter({ configType: 'flat', cwd: '/' });
const config = [
  {
    files: ['**/*.{ts,tsx,js,jsx,mts,cts,mjs,cjs}'],
    languageOptions: { parser, parserOptions: { ecmaFeatures: { jsx: true } } },
    plugins: reactPlugins,
    rules: Object.fromEntries(rules.split(',').map((rule) => [rule, 'error' as const])),
  },
];
const rows: unknown[][] = [];
for (const [path, shown] of readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'))) {
  const text = readFileSync(String(path), 'utf8');
  let messages: ReturnType<typeof linter.verify>;
  try {
    messages = linter.verify(text, config, { filename: String(path) });
  } catch (error) {
    rows.push([shown, '!crash', 1, 1, error instanceof Error ? error.message : String(error)]);
    continue;
  }
  for (const message of messages) {
    const hint = hints[String(message.ruleId)] ?? '';
    const upstream = message.message.endsWith(hint)
      ? message.message.slice(0, message.message.length - hint.length)
      : message.message;
    rows.push([
      shown,
      message.ruleId ?? '!fatal',
      message.line,
      message.column,
      upstream,
      message.endLine,
      message.endColumn,
    ]);
  }
}
writeFileSync(out, `${JSON.stringify(rows, null, 1)}\n`);
