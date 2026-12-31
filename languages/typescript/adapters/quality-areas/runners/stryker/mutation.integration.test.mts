import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { fieldOf, listOf, parseJson } from '../../../../../../shared/values/readers.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { MUTATION_REPORT_PATH } from '../scope/mutation-scope.mts';
import { mutationReport } from '../mutation.mts';

const tree = scratchTrees('mutation-run-');
const DEFAULTS = 'languages/typescript/preset/defaults';
const CRACO_CONFIG = '.nitpicker-diff-stryker.craco.jest.config.cjs';
const PLACEMENT =
  'src/a.ts:1:1 expressionMutantPlacer could not place mutants with type(s): "StringLiteral"';
const DRY_RUN = 'Error: There were failed tests in the initial test run.';

function options(manifest: object = { name: 'app' }): QualityAreaOptions {
  const projectRoot = tree({
    'package.json': JSON.stringify(manifest),
    'src/a.ts': 'export const a = 1;\n',
  });
  const policyRoot = tree({
    [`${DEFAULTS}/stryker.config.mjs`]:
      "export default { tsconfigFile: 'tsconfig.stryker.json', mutate: ['src/**/*.ts'], vitest: { configFile: 'vitest.config.ts' } };\n",
    [`${DEFAULTS}/tsconfig.stryker.json`]: '{ "files": ["src/a.ts"] }',
    [`${DEFAULTS}/vitest.config.ts`]: 'export default {};\n',
  });
  return testOptions({
    projectRoot,
    liveProjectRoot: PACKAGE_ROOT,
    policyRoot,
    analyzerName: 'mutation',
  });
}

function writeReport(projectRoot: string, text: string): void {
  const file = path.join(projectRoot, MUTATION_REPORT_PATH);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
}

function stryker(failures: readonly string[], report = '{"files":{}}') {
  const pending = [...failures];
  const configs: string[] = [];
  return {
    configs,
    run: (run: QualityAreaOptions, configPath: string) => {
      configs.push(readFileSync(configPath, 'utf8'));
      const failure = pending.shift();
      if (failure !== undefined) {
        throw new Error(failure);
      }
      writeReport(run.projectRoot, report);
    },
  };
}

describe('the Stryker run of a change', () => {
  it('is left out when no target is a file the config mutates', async () => {
    const fake = stryker([]);

    expect(await mutationReport(options(), ['docs/a.md'], fake.run)).toEqual({
      report: { files: {} },
    });
    expect(fake.configs).toEqual([]);
  });

  it('reads the report and removes what it wrote', async () => {
    const project = options();

    const outcome = await mutationReport(project, undefined, stryker([]).run);

    expect(outcome).toEqual({ report: { files: {} }, notes: [] });
    expect(existsSync(path.join(project.projectRoot, '.nitpicker-diff-stryker.config.mjs'))).toBe(
      false,
    );
  });

  it('runs again without a file that could not be instrumented', async () => {
    const fake = stryker([PLACEMENT]);

    const outcome = await mutationReport(options(), undefined, fake.run);

    expect(listOf(fieldOf(outcome, 'notes')).map((note) => fieldOf(note, 'rule'))).toEqual([
      'mutation-file-not-instrumented',
    ]);
    expect(fake.configs.map((config) => config.includes('"!src/a.ts"'))).toEqual([false, true]);
  });

  it.each([[[DRY_RUN]], [[PLACEMENT, DRY_RUN]]])(
    'says why it was skipped after %j',
    async (failures) => {
      const outcome = await mutationReport(options(), undefined, stryker(failures).run);

      expect(outcome.skipped?.map(({ message }) => message.split(' (')[0])).toEqual([
        'mutation skipped: tests fail',
      ]);
    },
  );

  it('passes on a failure it cannot explain, and refuses a report that is no object', async () => {
    await expect(
      mutationReport(options(), undefined, stryker(['Stryker crashed']).run),
    ).rejects.toThrow('Stryker crashed');
    await expect(mutationReport(options(), undefined, stryker([], '3').run)).rejects.toThrow(
      'The mutation report is not an object',
    );
  });

  it('writes a Jest config for a craco project', async () => {
    const project = options({
      name: 'app',
      scripts: { test: 'craco test' },
      devDependencies: { '@craco/craco': '7.1.0', 'react-scripts': '5.0.1' },
    });
    const written: boolean[] = [];

    await mutationReport(project, undefined, (run) => {
      written.push(existsSync(path.join(run.projectRoot, CRACO_CONFIG)));
      writeReport(run.projectRoot, '{}');
    });

    expect(written).toEqual([true]);
  });

  it('runs Stryker without checkers and type-checks only surviving head mutants', async () => {
    const project = options();
    writeFileSync(
      path.join(project.projectRoot, 'src/a.ts'),
      'export function add(a: number): number { return a + 1; }\n',
    );
    const report = JSON.stringify({
      files: {
        'src/a.ts': {
          mutants: [
            {
              mutatorName: 'ArithmeticOperator',
              replacement: "'bad'",
              status: 'Survived',
              location: { start: { line: 1, column: 49 }, end: { line: 1, column: 54 } },
            },
            {
              mutatorName: 'ArithmeticOperator',
              replacement: 'a - 1',
              status: 'Survived',
              location: { start: { line: 1, column: 49 }, end: { line: 1, column: 54 } },
            },
            {
              mutatorName: 'ArithmeticOperator',
              replacement: "'bad'",
              status: 'Killed',
              location: { start: { line: 1, column: 49 }, end: { line: 1, column: 54 } },
            },
          ],
        },
      },
    });
    const fake = stryker([], report);

    const headOutcome = await mutationReport(project, undefined, fake.run);
    const config = (fake.configs[0] ?? '').replaceAll(/^export default |;\n$/gu, '');
    expect(fieldOf(parseJson(config), 'checkers')).toEqual([]);
    expect(headOutcome.report?.files?.['src/a.ts']?.mutants?.map(({ status }) => status)).toEqual([
      'CompileError',
      'Survived',
      'Killed',
    ]);

    const baseOutcome = await mutationReport(
      { ...project, snapshot: 'base' },
      undefined,
      stryker([], report).run,
    );
    expect(baseOutcome.report?.files?.['src/a.ts']?.mutants?.map(({ status }) => status)).toEqual([
      'Survived',
      'Survived',
      'Killed',
    ]);
  });
});
