// Writes what the preset's eslint-plugin-cypress and eslint-plugin-playwright rules report (with its hints and file
// gates) for a list of files, for comparison with
// `nitpicker-engine typescript-lint --files <list> --rules <the same rules>`.
// `engine/tests/lint_rows` reads the rows to compare from the engine's report.
// Usage: node engine/parity/browser-test-rules-expected.mts <list> <out.json> [eslint|oxlint]
// `eslint` (the default) lints with ESLint and typescript-eslint's parser; `oxlint` runs the same rule objects as JS
// plugins of oxlint, as nitpicker runs them. Each line of the list is the path to read, a tab, and the path to report;
// a third column `cypress/declared-cy=1` lints that file with `cy` declared a global, as the engine's setting says.
// Rows are [file, rule, line, column, message, endLine, endColumn] with one-based UTF-16 columns.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import {
  browserTestPlugins,
  browserTestRuleIds,
} from '../../languages/typescript/preset/eslint-config/test-honesty/browser-tests/browser-test-rules.mts';

const [list, out, mode = 'eslint'] = process.argv.slice(2);
if (list === undefined || out === undefined) {
  throw new Error('usage: browser-test-rules-expected.mts <list> <out.json> [eslint|oxlint]');
}
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((line) => line !== '')
  .map((line) => line.split('\t'));
const displayOf = new Map(
  files.map(([file = '', display = file]) => [path.resolve(file), display]),
);
const DECLARED = 'cypress/declared-cy=1';
const declaresCy = (line: readonly string[]) => line.slice(2).includes(DECLARED);
type Row = [string, string, number, number, string, number?, number?];

function eslintRows(): Row[] {
  const linter = new Linter({ cwd: '/' });
  const rows: Row[] = [];
  for (const line of files) {
    const [file = '', display = file] = line;
    const messages = linter.verify(
      readFileSync(file, 'utf8'),
      [
        {
          files: ['**/*.{ts,tsx,js,jsx,mts,cts,mjs,cjs}'],
          languageOptions: {
            parser,
            sourceType: 'module',
            globals: declaresCy(line) ? { cy: 'readonly' } : {},
            parserOptions: { ecmaFeatures: { jsx: true } },
          },
          linterOptions: { noInlineConfig: true, reportUnusedDisableDirectives: 'off' },
          plugins: browserTestPlugins,
          rules: Object.fromEntries(browserTestRuleIds.map((id) => [id, 'error'])),
        },
      ],
      { filename: file },
    );
    for (const message of messages.filter(({ ruleId }) => ruleId !== null)) {
      const ends = message.endLine === undefined ? [] : [message.endLine, message.endColumn ?? 0];
      rows.push([
        display,
        message.ruleId ?? '',
        message.line,
        message.column,
        message.message,
        ...ends,
      ] as Row);
    }
  }
  return rows;
}

function place(text: string, offset: number): [number, number] {
  const before = Buffer.from(text, 'utf8').subarray(0, offset).toString('utf8').replace(/^﻿/u, '');
  const lines = before.split(/\r\n|[\r\n\u2028\u2029]/u);
  return [lines.length, (lines.at(-1) ?? '').length + 1];
}

function oxlintRows(): Row[] {
  const require = createRequire(import.meta.url);
  const oxlint = path.join(path.dirname(require.resolve('oxlint/package.json')), 'bin', 'oxlint');
  const rules = pathToFileURL(
    path.resolve(
      'languages/typescript/preset/eslint-config/test-honesty/browser-tests/browser-test-rules.mts',
    ),
  ).href;
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-browser-rules-'));
  const plugins = ['cypress', 'playwright'].map((name) => {
    const plugin = path.join(work, `${name}.mjs`);
    writeFileSync(
      plugin,
      `import { browserTestPlugins } from ${JSON.stringify(rules)};\n` +
        `export default { meta: { name: 'js-${name}' }, rules: browserTestPlugins.${name}.rules };\n`,
    );
    return plugin;
  });
  const config = path.join(work, 'oxlintrc.json');
  writeFileSync(
    config,
    JSON.stringify({
      plugins: [],
      jsPlugins: plugins,
      categories: Object.fromEntries(
        ['correctness', 'suspicious', 'pedantic', 'perf', 'restriction', 'style', 'nursery'].map(
          (category) => [category, 'off'],
        ),
      ),
      rules: Object.fromEntries(browserTestRuleIds.map((id) => [`js-${id}`, 'error'])),
      overrides: files
        .filter(declaresCy)
        .map(([file = '']) => ({ files: [path.resolve(file)], globals: { cy: 'readonly' } })),
    }),
  );
  type Diagnostic = {
    code?: string;
    filename: string;
    message: string;
    labels: { span: { offset: number; length: number } }[];
  };
  const rows: Row[] = [];
  const paths = files.map(([file = '']) => path.resolve(file));
  for (let at = 0; at < paths.length; at += 500) {
    const linted = spawnSync(
      oxlint,
      ['-c', config, '--format', 'json', ...paths.slice(at, at + 500)],
      {
        encoding: 'utf8',
        maxBuffer: 1 << 30,
      },
    );
    const report: { diagnostics: Diagnostic[] } = JSON.parse(linted.stdout);
    for (const { code = '', filename, message, labels } of report.diagnostics) {
      const rule = /^js-(cypress|playwright)\((.+)\)$/u.exec(code);
      const span = labels[0]?.span;
      if (rule === null || span === undefined) {
        continue;
      }
      const full = path.resolve(filename);
      const text = readFileSync(full, 'utf8');
      const display = displayOf.get(full) ?? filename;
      rows.push([
        display,
        `${rule[1]}/${rule[2]}`,
        ...place(text, span.offset),
        message,
        ...place(text, span.offset + span.length),
      ]);
    }
  }
  rmSync(work, { recursive: true, force: true });
  return rows;
}

const rows = mode === 'oxlint' ? oxlintRows() : eslintRows();
const ordered = rows.sort((left, right) =>
  JSON.stringify(left).localeCompare(JSON.stringify(right)),
);
writeFileSync(out, `[\n${ordered.map((row) => JSON.stringify(row)).join(',\n')}\n]\n`);
