// Writes what a typed rule of nitpicker's ESLint plugin reports, with the JavaScript compiler's program, for
// comparison with
// `nitpicker-engine typescript-lint --files <list> --rules <rule> --project <tsconfig>`.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/typescript-typed-rule-expected.mts <tsconfig> <list> <out.json> <rule> [options] [settings]
// A `<tsconfig>` of `-` runs the rule without types, as on a file outside the TypeScript project.
// Each line of the list is the path to read, a tab, and the path to report. `options` is the rule's options array.
// A `rule` with a `react-x/` prefix is the preset's React rule of that name, one with a `functional/` prefix the
// preset's eslint-plugin-functional rule; `settings` are ESLint's shared settings.
// With NITPICKER_PARITY_FIXES=1, each row also carries the fix and suggestions ESLint gives, in the cells the engine
// writes after the conditions: `[start, end, text]` and `[[messageId, [start, end, text], data]]`; `data` keeps its
// text and number values only, the ones the engine replay passes on.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { type ESLint, Linter } from 'eslint';
import { isRuleModule } from '../../shared/values/readers.mts';
import { ruleModulesNamed } from '../../languages/typescript/preset/eslint-plugin/plugin-rules.mts';
import { ruleLoaders } from '../../languages/typescript/preset/eslint-plugin/rules.generated.mts';
import { reactPlugins } from '../../languages/typescript/preset/eslint-config/react/react-plugins.mts';
import { functionalPlugin } from '../../languages/typescript/preset/eslint-plugin/type-identity/functional-plugin.mts';
const directoryRules = await ruleModulesNamed(Object.keys(ruleLoaders));

const [tsconfig, list, out, rule, ruleOptions = '[]', shared = '{}'] = process.argv.slice(2);
if (tsconfig === undefined || list === undefined || out === undefined || rule === undefined) {
  throw new Error(
    'usage: typescript-typed-rule-expected.mts <tsconfig> <list> <out.json> <rule> [options]',
  );
}
const options: unknown[] = JSON.parse(ruleOptions);
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'));
const react = rule.startsWith('react-x/');
const functional = rule.startsWith('functional/');
const ruleId = react || functional ? rule : `nitpicker/${rule}`;
function chosenPlugin(name: string): [string, ESLint.Plugin] {
  if (react) {
    const reactX = reactPlugins['react-x'];
    if (reactX === undefined) {
      throw new Error('the preset has no react-x plugin');
    }
    return ['react-x', reactX];
  }
  if (functional) {
    return ['functional', functionalPlugin];
  }
  const own = directoryRules[name];
  if (!isRuleModule(own)) {
    throw new TypeError(`${name} is not an ESLint rule module`);
  }
  return ['nitpicker', { rules: { [name]: own } }];
}
const plugins: Record<string, ESLint.Plugin> = Object.fromEntries([chosenPlugin(rule)]);
const withFixes = process.env['NITPICKER_PARITY_FIXES'] === '1';
const editCell = (edit: Linter.LintMessage['fix']) =>
  edit === undefined ? null : [edit.range[0], edit.range[1], edit.text];
const plainData = (data: unknown) =>
  Object.fromEntries(
    Object.entries(data ?? {}).filter(
      ([, value]) => typeof value === 'string' || typeof value === 'number',
    ),
  );
function fixCells(row: unknown[], message: Linter.LintMessage): unknown[] {
  const suggest = (message.suggestions ?? []).map((suggestion) => [
    suggestion.messageId,
    editCell(suggestion.fix),
    'data' in suggestion ? plainData(suggestion.data) : null,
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
const linter = new Linter({
  cwd: tsconfig === '-' ? path.parse(process.cwd()).root : path.dirname(path.resolve(tsconfig)),
});
const program =
  tsconfig === '-'
    ? {}
    : { project: path.resolve(tsconfig), tsconfigRootDir: path.dirname(path.resolve(tsconfig)) };
const rows = [];
for (const [file = '', display = file] of files) {
  const messages = linter.verify(
    readFileSync(file, 'utf8'),
    [
      {
        files: ['**/*.ts', '**/*.tsx', '**/*.mts', '**/*.cts', '**/*.js'],
        languageOptions: {
          parser,
          sourceType: 'module',
          parserOptions: program,
        },
        linterOptions: { noInlineConfig: true },
        plugins,
        settings: JSON.parse(shared),
        rules: { [ruleId]: ['error', ...options] },
      },
    ],
    { filename: path.resolve(file) },
  );
  for (const message of messages) {
    const row = [
      display,
      message.ruleId,
      message.line,
      message.column,
      message.message,
      ...(message.endLine === undefined ? [] : [message.endLine, message.endColumn]),
    ];
    rows.push(withFixes ? fixCells(row, message) : row);
  }
}
writeFileSync(out, JSON.stringify(rows, undefined, 1));
