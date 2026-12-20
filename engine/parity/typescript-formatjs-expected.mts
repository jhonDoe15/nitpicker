// Writes what the preset's wrapped eslint-plugin-formatjs rules report for the files of a folder, with the options and
// `settings.formatjs` the preset gives them, for comparison with `nitpicker-engine typescript-lint` on the same files.
// A rule that throws on a file is the engine's `_HandBack` row for that file, with the rules that threw, sorted.
// Usage: node engine/parity/typescript-formatjs-expected.mts <fixture folder> <out.json>
// Rows are [file, rule, line, column, message, endLine, endColumn] with ESLint's one-based columns in UTF-16 units.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { linterConfigs } from '../../languages/typescript/preset/eslint-config/typed/config-types.mts';
import { i18nPlugin } from '../../languages/typescript/preset/eslint-config/i18n/i18n-plugin.mts';
import { i18nRules } from '../../languages/typescript/preset/eslint-config/i18n/i18n-rules.mts';

/** The preset's `i18n.functionNames` the engine test gives (`typescript_formatjs_rules.rs`). */
const SETTINGS = { formatjs: { additionalFunctionNames: ['t'] } };

const [folder, out] = process.argv.slice(2);
if (folder === undefined || out === undefined) {
  throw new Error('usage: typescript-formatjs-expected.mts <fixture folder> <out.json>');
}
const linter = new Linter({ cwd: path.resolve(folder) });
const settings = Object.entries(i18nRules).map(
  ([name, { setting }]) => [`formatjs/${name}`, setting] as const,
);

function verify(name: string, text: string, rules: readonly (readonly [string, unknown])[]) {
  return linter.verify(
    text,
    linterConfigs([
      {
        files: ['**/*.ts', '**/*.tsx'],
        languageOptions: { parser, sourceType: 'module' },
        linterOptions: { noInlineConfig: true },
        plugins: { formatjs: i18nPlugin },
        settings: SETTINGS,
        rules: Object.fromEntries(rules),
      },
    ]),
    { filename: name },
  );
}

function throws(name: string, text: string, rule: readonly [string, unknown]): boolean {
  try {
    verify(name, text, [rule]);
    return false;
  } catch {
    return true;
  }
}

const rows: unknown[][] = [];
for (const name of readdirSync(folder).toSorted()) {
  const text = readFileSync(path.join(folder, name), 'utf8');
  const thrown = settings.filter((rule) => throws(name, text, rule)).map(([ruleId]) => ruleId);
  if (thrown.length > 0) {
    rows.push([name, '_HandBack', 1, 1, thrown.toSorted().join(',')]);
  }
  const kept = settings.filter(([ruleId]) => !thrown.includes(ruleId));
  for (const message of verify(name, text, kept)) {
    if (message.ruleId === null) {
      throw new Error(`${name}: ${message.message}`);
    }
    const row = [name, message.ruleId, message.line, message.column, message.message];
    rows.push([...row, message.endLine, message.endColumn]);
  }
}
writeFileSync(out, JSON.stringify(rows.toSorted(), undefined, 1));
