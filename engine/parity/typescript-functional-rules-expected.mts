// Writes what oxlint reports when it runs eslint-plugin-functional's no-classes, no-let and no-this-expressions with
// their default options as a JS plugin, as nitpicker runs them, for comparison with
// `nitpicker-engine typescript-lint` on the same files.
// Usage: node engine/parity/typescript-functional-rules-expected.mts <fixture folder> <out.json>
// Every file in the folder is linted. Rows are [file, rule, line, column, message, endLine, endColumn] with ESLint's
// one-based columns in UTF-16 units.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';

const RULES = ['no-classes', 'no-let', 'no-this-expressions'];
const [folder, out] = process.argv.slice(2);
if (folder === undefined || out === undefined) {
  throw new Error('usage: typescript-functional-rules-expected.mts <fixture folder> <out.json>');
}
const require = createRequire(import.meta.url);
const functionalPlugin = require.resolve('eslint-plugin-functional');
const oxlint = path.join(path.dirname(require.resolve('oxlint/package.json')), 'bin', 'oxlint');
const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-functional-rules-'));
const plugin = path.join(work, 'plugin.mjs');
writeFileSync(
  plugin,
  `import functional from ${JSON.stringify(functionalPlugin)};\n` +
    `const names = ${JSON.stringify(RULES)};\n` +
    "export default { meta: { name: 'js-functional' }, " +
    'rules: Object.fromEntries(names.map((name) => [name, functional.rules[name]])) };\n',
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
    rules: Object.fromEntries(RULES.map((name) => [`js-functional/${name}`, 'error'])),
  }),
);
const files = readdirSync(folder).sort();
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

const rows = report.diagnostics.map(({ code = '', filename, message, labels }) => {
  const rule = /^js-functional\((.+)\)$/u.exec(code)?.[1];
  const span = labels[0]?.span;
  if (rule === undefined || span === undefined) {
    throw new Error(`oxlint did not lint ${filename}: ${message}`);
  }
  const text = readFileSync(path.join(folder, filename), 'utf8');
  return [
    filename,
    `functional/${rule}`,
    ...place(text, span.offset),
    message,
    ...place(text, span.offset + span.length),
  ];
});
const ordered = rows.sort((left, right) =>
  JSON.stringify(left).localeCompare(JSON.stringify(right)),
);
writeFileSync(out, `[\n${ordered.map((row) => JSON.stringify(row)).join(',\n')}\n]\n`);
