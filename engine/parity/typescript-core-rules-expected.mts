// Writes what oxlint reports when it runs ESLint's no-dupe-args, no-octal, no-restricted-syntax and
// preserve-caught-error as a JS plugin, as nitpicker runs them, for comparison with
// `nitpicker-engine typescript-lint` on the same files.
// Usage: node engine/parity/typescript-core-rules-expected.mts <fixture folder> <out.json>
// The folder's options.json gives each rule's options under `default`, and under a file's name the only rules that
// file is linted with; every other file in the folder is linted. Rows are
// [file, rule, line, column, message, endLine, endColumn] with ESLint's one-based columns in UTF-16 units.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';

const [folder, out] = process.argv.slice(2);
if (folder === undefined || out === undefined) {
  throw new Error('usage: typescript-core-rules-expected.mts <fixture folder> <out.json>');
}
const require = createRequire(import.meta.url);
const eslintApi = require.resolve('eslint/use-at-your-own-risk');
const oxlint = path.join(path.dirname(require.resolve('oxlint/package.json')), 'bin', 'oxlint');
const given: Record<string, Record<string, unknown[]>> = JSON.parse(
  readFileSync(path.join(folder, 'options.json'), 'utf8'),
);
const { default: options = {}, ...only } = given;
const enabled = (rules: Record<string, unknown[]>) =>
  Object.fromEntries(
    Object.keys(options).map((name) => {
      const ruleOptions = rules[name];
      return [
        `js-eslint-core/${name}`,
        ruleOptions === undefined ? 'off' : ['error', ...ruleOptions],
      ];
    }),
  );
const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-core-rules-'));
const plugin = path.join(work, 'plugin.mjs');
writeFileSync(
  plugin,
  `import { builtinRules } from ${JSON.stringify(eslintApi)};\n` +
    `const names = ${JSON.stringify(Object.keys(options))};\n` +
    "export default { meta: { name: 'js-eslint-core' }, " +
    'rules: Object.fromEntries(names.map((name) => [name, builtinRules.get(name)])) };\n',
);
const config = path.join(work, 'oxlintrc.json');
writeFileSync(
  config,
  JSON.stringify({
    plugins: [],
    jsPlugins: [plugin],
    categories: Object.fromEntries(
      ['correctness', 'suspicious', 'pedantic', 'perf', 'restriction', 'style', 'nursery'].map(
        (category) => [category, 'off'],
      ),
    ),
    rules: enabled(options),
    overrides: Object.entries(only).map(([file, rules]) => ({
      files: [`**/${file}`],
      rules: enabled(rules),
    })),
  }),
);
const files = readdirSync(folder)
  .filter((name) => name !== 'options.json')
  .sort();
type Diagnostic = {
  code?: string;
  filename: string;
  message: string;
  labels: { span: { offset: number; length: number } }[];
};
const linted = spawnSync(oxlint, ['-c', config, '--format', 'json', ...files], {
  cwd: folder,
  encoding: 'utf8',
  maxBuffer: 1 << 30,
});
const report: { diagnostics: Diagnostic[] } = JSON.parse(linted.stdout);
rmSync(work, { recursive: true, force: true });

function place(text: string, offset: number): [number, number] {
  const before = Buffer.from(text, 'utf8')
    .subarray(0, offset)
    .toString('utf8')
    .replace(/^\uFEFF/u, '');
  const lines = before.split(/\r\n|[\r\n\u2028\u2029]/u);
  return [lines.length, (lines.at(-1) ?? '').length + 1];
}

const rows = report.diagnostics.flatMap(({ code = '', filename, message, labels }) => {
  const rule = /^js-eslint-core\((.+)\)$/u.exec(code)?.[1];
  const span = labels[0]?.span;
  if (rule === undefined || span === undefined) {
    throw new Error(`oxlint did not lint ${filename}: ${message}`);
  }
  const text = readFileSync(path.join(folder, filename), 'utf8');
  return [
    [
      filename,
      rule,
      ...place(text, span.offset),
      message,
      ...place(text, span.offset + span.length),
    ],
  ];
});
const ordered = rows
  .map((row) => [row[0], row[1], row[2], row[3], row[4], row[5], row[6]])
  .sort((left, right) => JSON.stringify(left).localeCompare(JSON.stringify(right)));
writeFileSync(out, `[\n${ordered.map((row) => JSON.stringify(row)).join(',\n')}\n]\n`);
