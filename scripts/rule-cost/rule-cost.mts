import { globSync } from 'node:fs';
import path from 'node:path';
import { ESLint, type Linter } from 'eslint';
import * as typescriptParser from '@typescript-eslint/parser';
import { nitpickerRules } from '../../languages/typescript/preset/eslint-plugin/index.mts';
import { warmTypes } from './type-warmup.mts';
import { evenSample, ruleCosts, ruleTimes, unexpectedCosts } from './costly-rules.mts';

const toolRoot = path.resolve(import.meta.dirname, '../..');
const SOURCES = '{core,shared,languages/typescript}/**/*.mts';
const SKIPPED = /(?:^|\/)(?:fixtures|node_modules)\//u;
const DEFAULT_FILES = 400;
const LISTED = 15;
const TIME_WIDTH = 8;
const FACTOR_WIDTH = 6;
const PARSER_OPTIONS = { project: './tsconfig.json', tsconfigRootDir: toolRoot };
const KNOWN_COSTLY = new Map([
  ['nitpicker/no-decided-condition', 'asks the solver about each condition'],
  [
    'nitpicker/no-presence-truthiness',
    'resolves, once per program, the calls and writes that pass an empty string, 0 or false',
  ],
  [
    'nitpicker/hover-test-needs-keyboard',
    'the first React test rule on a file follows its imports to find test helpers; the others reuse that',
  ],
]);

function sampledFiles(requested: number): string[] {
  const files = globSync(SOURCES, { cwd: toolRoot })
    .map((file) => file.replaceAll('\\', '/'))
    .filter((file) => !SKIPPED.test(file))
    .toSorted((first, second) => first.localeCompare(second));
  return evenSample(files, requested);
}

function ownRulesConfig(): Linter.Config[] {
  const parser: Linter.Parser = typescriptParser;
  const plugin: ESLint.Plugin = nitpickerRules;
  return [
    {
      files: ['**/*.mts'],
      languageOptions: {
        parser,
        parserOptions: PARSER_OPTIONS,
      },
      plugins: { nitpicker: plugin },
      rules: Object.fromEntries(
        Object.keys(nitpickerRules.rules).map((rule) => [`nitpicker/${rule}`, 'error']),
      ),
    },
  ];
}

async function main(requested: string | undefined): Promise<number> {
  const count = Number(requested ?? DEFAULT_FILES);
  if (!Number.isInteger(count) || count < 1) {
    throw new Error(
      `The number of files to sample must be a positive whole number, not ${String(requested)}`,
    );
  }
  const files = sampledFiles(count);
  const { ms: typeMs } = warmTypes(
    files.map((file) => path.join(toolRoot, file)),
    PARSER_OPTIONS,
  );
  const eslint = new ESLint({
    cwd: toolRoot,
    overrideConfigFile: true,
    overrideConfig: ownRulesConfig(),
    stats: true,
  });
  const costs = ruleCosts(ruleTimes(await eslint.lintFiles(files)));
  const lines = costs.slice(0, LISTED).map(({ rule, ms, timesMean, costly }) => {
    const note = costly ? `  (costly: ${KNOWN_COSTLY.get(rule) ?? 'not expected'})` : '';
    const time = `${String(Math.round(ms)).padStart(TIME_WIDTH)} ms`;
    return `${time}  ${timesMean.toFixed(1).padStart(FACTOR_WIDTH)}x  ${rule}${note}`;
  });
  const unexpected = unexpectedCosts(costs, new Set(KNOWN_COSTLY.keys()));
  process.stdout.write(
    [
      `Rule time over ${String(files.length)} files, ${String(costs.length)} rules; x = times the mean rule:`,
      `Type program build and type check of the ${String(files.length)} sampled files: ${String(Math.round(typeMs))} ms (not in the rule times).`,
      ...lines,
      unexpected.length === 0
        ? 'No rule outside the known costly ones takes fifteen times the mean.'
        : `Fifteen times the mean or more: ${unexpected.map(({ rule }) => rule).join(', ')}. ` +
          'Make the rule cheaper, or add it to KNOWN_COSTLY in scripts/rule-cost/rule-cost.mts ' +
          'with the reason in the pull request.',
      '',
    ].join('\n'),
  );
  return unexpected.length === 0 ? 0 : 1;
}

process.exitCode = await main(process.argv[2]);
