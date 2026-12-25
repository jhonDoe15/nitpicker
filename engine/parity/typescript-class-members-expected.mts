// Writes what typescript-eslint's no-unused-private-class-members reports, for comparison with
// `nitpicker-engine typescript-lint --rules @typescript-eslint/no-unused-private-class-members` on the same files.
// Usage: node engine/parity/typescript-class-members-expected.mts <fixture folder> <out.json>
// Rows are [file, rule, line, column, message, endLine, endColumn] with ESLint's one-based columns in UTF-16 units.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { Linter } from 'eslint';
import tseslint from 'typescript-eslint';

const RULE = '@typescript-eslint/no-unused-private-class-members';
const [folder, out] = process.argv.slice(2);
if (folder === undefined || out === undefined) {
  throw new Error('usage: typescript-class-members-expected.mts <fixture folder> <out.json>');
}
const linter = new Linter();
const rows = readdirSync(folder)
  .sort()
  .flatMap((name) => {
    const text = readFileSync(path.join(folder, name), 'utf8');
    const messages = linter.verify(
      text,
      {
        files: ['**/*.ts', '**/*.tsx'],
        languageOptions: {
          parser: tseslint.parser as Linter.Parser,
          parserOptions: { ecmaFeatures: { jsx: true } },
        },
        linterOptions: { reportUnusedDisableDirectives: 'off' },
        plugins: { '@typescript-eslint': tseslint.plugin as object },
        rules: { [RULE]: 'error' },
      },
      { filename: name },
    );
    return messages.map((found) => {
      if (found.ruleId !== RULE) {
        throw new Error(`ESLint did not lint ${name}: ${found.message}`);
      }
      const { ruleId, line, column, message, endLine, endColumn } = found;
      return [name, ruleId, line, column, message, endLine, endColumn];
    });
  });
writeFileSync(out, `[\n${rows.map((row) => JSON.stringify(row)).join(',\n')}\n]\n`);
