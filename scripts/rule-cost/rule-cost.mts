import { globSync } from 'node:fs';
import path from 'node:path';
import { ESLint, type Linter } from 'eslint';
import * as typescriptParser from '@typescript-eslint/parser';
import { nitpickerRules } from '../../languages/typescript/preset/eslint-plugin/index.mts';
import { warmTypes } from './type-warmup.mts';
import { costReport, evenSample, ruleCosts, ruleTimes, sampleCount } from './costly-rules.mts';

const toolRoot = path.resolve(import.meta.dirname, '../..');
const SOURCES = '{core,shared,languages/typescript}/**/*.mts';
const SKIPPED = /(?:^|\/)(?:fixtures|node_modules)\//u;
const PARSER_OPTIONS = { project: './tsconfig.json', tsconfigRootDir: toolRoot };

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
  const files = sampledFiles(sampleCount(requested));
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
  const report = costReport(costs, files.length, typeMs);
  process.stdout.write(report.text);
  return report.exitCode;
}

process.exitCode = await main(process.argv[2]);
