import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { ESLint } from 'eslint';
import ts from 'typescript';
import tseslint from 'typescript-eslint';

import { probe } from './probe.mts';

const [project = '.', engine = '', compiler = ''] = process.argv.slice(2);
const root = path.resolve(project);
const config = ts.readConfigFile(path.join(root, 'tsconfig.json'), (file) => ts.sys.readFile(file));
const files = ts
  .parseJsonConfigFileContent(config.config ?? {}, ts.sys, root)
  .fileNames.filter((file) => !file.endsWith('.d.ts') && !file.includes('/node_modules/'))
  .map((file) => path.relative(root, file))
  .sort();

const linter = new ESLint({
  cwd: root,
  overrideConfigFile: true,
  overrideConfig: [
    {
      files: ['**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs}'],
      languageOptions: {
        parser: tseslint.parser,
        parserOptions: { project: './tsconfig.json', tsconfigRootDir: root },
      },
      plugins: { '@typescript-eslint': tseslint.plugin },
      rules: {
        '@typescript-eslint/no-floating-promises': [
          'error',
          { ignoreVoid: false, checkThenables: false },
        ],
      },
      linterOptions: { reportUnusedDisableDirectives: 'off', noInlineConfig: true },
    },
  ],
});
const floating = new Set(
  (await linter.lintFiles(files)).flatMap((result) =>
    result.messages
      .filter((message) => message.ruleId === '@typescript-eslint/no-floating-promises')
      .map((message) => `${path.relative(root, result.filePath)}:${String(message.line)}`),
  ),
);

const started = Date.now();
const rows = probe(root, files, engine, compiler);
const seconds = (Date.now() - started) / 1000;

const unanswered = rows.filter((row) => row[1].startsWith('!'));
const starts = rows.filter((row) => !row[1].startsWith('!'));
const direct = new Set(
  starts
    .filter((row) => !row[4].includes(', which calls '))
    .map((row) => `${row[0]}:${String(row[2])}`),
);
const line = (place: string): string => {
  const [file = '', number = '1'] = place.split(':');
  return `${place}  ${(readFileSync(path.join(root, file), 'utf8').split('\n')[Number(number) - 1] ?? '').trim()}`;
};
const report = (title: string, places: readonly string[]): void => {
  console.log(`\n${title}: ${String(places.length)}`);
  for (const place of places) console.log(line(place));
};
console.log(
  `${String(files.length)} files, ${String(starts.length)} starts (${String(direct.size)} lines start directly), ${String(floating.size)} floating lines, ${seconds.toFixed(1)} s`,
);
report('floating and not a start', [...floating].filter((place) => !direct.has(place)).sort());
report('direct start and not floating', [...direct].filter((place) => !floating.has(place)).sort());
const counted = new Map<string, number>();
for (const row of starts) {
  const kind = `${row[4].includes(', which calls ') ? 'inherited' : 'direct'} ${row[4].slice(row[4].indexOf('(') + 1, row[4].indexOf(':'))}`;
  counted.set(kind, (counted.get(kind) ?? 0) + 1);
}
console.log(
  [...counted]
    .sort()
    .map(([kind, count]) => `${kind}: ${String(count)}`)
    .join('\n'),
);
if (process.env['LEFTOVER_ROWS'] !== undefined)
  writeFileSync(process.env['LEFTOVER_ROWS'], JSON.stringify(starts));
report(
  'inherited starts',
  starts
    .filter((row) => row[4].includes(', which calls '))
    .map((row) => `${row[0]}:${String(row[2])}`),
);
report(
  'left to the plugin',
  unanswered.map((row) => `${row[0]}:1`),
);
