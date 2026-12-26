// Writes what eslint-plugin-react-hooks reports for a list of files, in the rows `engine/tests/lint_rows` reads from
// `nitpicker-engine typescript-lint --files <list> --rules <rules>`: suggestions as the engine
// writes a suggestion described by its text, and a `_HandBack` row where the rule throws.
// Usage: node engine/parity/react-hooks-expected.mts <list> <out.json> <rules>
// Each line of the list is the path to read, a tab, and the path to report.
import { readFileSync, writeFileSync } from 'node:fs';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import hooks from 'eslint-plugin-react-hooks';

const [list, out, rules] = process.argv.slice(2);
if (list === undefined || out === undefined || rules === undefined) {
  throw new Error('usage: react-hooks-expected.mts <list> <out.json> <rules>');
}
const linter = new Linter({ configType: 'flat', cwd: '/' });
const configFor = (rule: string) => [
  {
    files: ['**/*.{ts,tsx,js,jsx,mts,cts,mjs,cjs}'],
    languageOptions: { parser, parserOptions: { ecmaFeatures: { jsx: true } } },
    plugins: { 'react-hooks': { rules: hooks.rules } },
    rules: { [rule]: 'error' } satisfies Linter.RulesRecord,
  },
];

function rowsOf(text: string, path: string, shown: string, rule: string): unknown[][] {
  try {
    return linter.verify(text, configFor(rule), { filename: path }).map((message) => {
      const place = [
        message.line,
        message.column,
        message.message,
        message.endLine,
        message.endColumn,
      ];
      const suggestions = (message.suggestions ?? []).map(({ desc, fix }) => [
        '',
        [fix.range[0], fix.range[1], fix.text],
        { desc },
      ]);
      const row = [shown, message.ruleId ?? '!fatal', ...place];
      return suggestions.length === 0 ? row : [...row, null, null, suggestions];
    });
  } catch {
    return [[shown, '_HandBack', 1, 1, rule]];
  }
}

const rows: unknown[][] = [];
for (const [path, shown] of readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'))) {
  const text = readFileSync(String(path), 'utf8');
  for (const rule of rules.split(',')) {
    rows.push(...rowsOf(text, String(path), String(shown ?? path), rule));
  }
}
writeFileSync(out, `${JSON.stringify(rows, null, 1)}\n`);
