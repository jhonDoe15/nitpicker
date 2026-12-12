// Writes what the React preset's react-x and react-dom rules report for a list of files, without the preset's
// hints, for comparison with `nitpicker-engine typescript-lint --format legacy --files <list> --rules <rules>`.
// Usage: node engine/parity/react-x-rules-expected.mts <list> <out.json> <rules>
// Each line of the list is the path to read, a tab, and the path to report.
import { readFileSync, writeFileSync } from 'node:fs';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { reactPlugins } from '../../languages/typescript/preset/eslint-config/react/react-plugins.mts';
import {
  reactDomHints,
  reactXHints,
} from '../../languages/typescript/preset/eslint-config/react/rules/third-party-rules.mts';

const [list, out, rules] = process.argv.slice(2);
if (list === undefined || out === undefined || rules === undefined) {
  throw new Error('usage: react-x-rules-expected.mts <list> <out.json> <rules>');
}
const hints: Record<string, string> = Object.fromEntries([
  ...Object.entries(reactXHints).map(([name, hint]) => [`react-x/${name}`, hint]),
  ...Object.entries(reactDomHints).map(([name, hint]) => [`react-dom/${name}`, hint]),
]);
const linter = new Linter({ configType: 'flat', cwd: '/' });
const config = [
  {
    files: ['**/*.{ts,tsx,js,jsx,mts,cts,mjs,cjs}'],
    languageOptions: { parser, parserOptions: { ecmaFeatures: { jsx: true } } },
    plugins: reactPlugins,
    rules: Object.fromEntries(rules.split(',').map((rule) => [rule, 'error'])),
  },
];
const rows: unknown[][] = [];
for (const [path, shown] of readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'))) {
  const text = readFileSync(String(path), 'utf8');
  for (const message of linter.verify(text, config, { filename: String(path) })) {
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
