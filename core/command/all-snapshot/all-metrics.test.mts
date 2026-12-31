import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { checkoutModuleUrl } from '../../../shared/paths/checkout-module.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { runCli as nitpickerCli } from '../../cli.mts';
import { finding } from '../../diff/execution/test-support/analyzer-findings.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { captureOutput } from '../../diff/reporting/test-support/output-capture.mts';
import type { FixtureInvocationContext } from '../test-support/fixture-types.mts';
import { fakeAnalyzer, useCliFixtures } from '../test-support/cli-harness.mts';

const { createRepository, makeOutputRoot, makeTemporaryRoot, runCli } =
  useCliFixtures(nitpickerCli);

const MEASURED = 'measured.json';
const STRUCTURE = checkoutModuleUrl(
  new URL('../../../shared/rules/structure.mjs', import.meta.url),
);
const NOTE = finding({
  tool: 'structure',
  path: 'src/a.ts',
  identity: 'design-note',
  classification: 'descriptive',
});
const SCRIPT = [
  `import { readFileSync } from 'node:fs';`,
  `import { evaluateStructure } from ${JSON.stringify(STRUCTURE.href)};`,
  `const measured = JSON.parse(readFileSync(process.argv[1], 'utf8'));`,
  `const findings = [...evaluateStructure(measured, 'structure'), ${JSON.stringify(NOTE)}];`,
  `process.stdout.write(JSON.stringify({ findings }));`,
].join('\n');

function measured(lines: number): string {
  return JSON.stringify({
    summary: { files: 1 },
    functions: [
      { file: 'src/a.ts', name: 'long', sourceHash: 'h', start: 1, end: lines, lines },
      { file: 'src/a.ts', name: 'short', sourceHash: 'i', start: 200, end: 203, lines: 4 },
    ],
  });
}

function structureAnalyzer() {
  return {
    ...fakeAnalyzer('structure'),
    findingExitCodes: [],
    createInvocation: ({ projectRoot, policyRoot }: FixtureInvocationContext) => ({
      command: process.execPath,
      args: ['--input-type=module', '-e', SCRIPT, path.join(projectRoot, MEASURED)],
      cwd: policyRoot,
    }),
  };
}

function setup() {
  const repository = createRepository({ [MEASURED]: measured(90), 'src/a.ts': 'export {};\n' });
  const cacheDirectory = makeTemporaryRoot('nitpicker-metrics-cache-');
  async function run(flags: readonly string[]) {
    const outputRoot = makeOutputRoot();
    const output = captureOutput();
    const exitCode = await runCli({
      arguments_: ['--output', outputRoot, ...flags],
      environment: { NITPICKER_CACHE_DIR: cacheDirectory, NO_COLOR: '1' },
      currentProjectRoot: repository.root,
      analyzers: [structureAnalyzer()],
      stdout: output.stdout,
      stderr: output.stderr,
      progress: output.stderr,
    });
    function report(name: string): readonly unknown[] {
      return listOf(parseJson(readFileSync(path.join(outputRoot, name), 'utf8')));
    }
    return { exitCode, report, cached: output.stderrText.includes('head 1 analyzer cached') };
  }
  return { repository, run };
}

function isMetric(entry: unknown): boolean {
  return fieldOf(entry, 'metric') !== undefined;
}

describe('the metrics of a full check', () => {
  it('leaves them out and brings them back with --metrics, with every other finding the same', async () => {
    const { run } = setup();
    const plain = await run(['--all', '--no-cache']);
    const full = await run(['--all', '--no-cache', '--metrics']);
    const findings = plain.report('findings.json');

    expect(findings.map((entry) => textOf(fieldOf(entry, 'classification'))).toSorted()).toEqual([
      'descriptive',
      'enforceable',
    ]);
    expect(findings).toEqual(full.report('findings.json').filter((entry) => !isMetric(entry)));
    expect(full.report('findings.json').filter(isMetric)).toHaveLength(3);
    expect([plain.exitCode, full.exitCode]).toEqual([1, 1]);
  });

  it('keeps cached findings without them away from the runs that need them', async () => {
    const { repository, run } = setup();
    writeFiles(repository.root, { [MEASURED]: measured(95) });
    const base = ['--base', repository.baseRef, '--quick'];
    await run(['--all', '--quick']);

    const repeated = await run(['--all', '--quick']);
    const full = await run(['--all', '--quick', '--metrics']);
    const comparison = await run(base);

    expect([repeated.cached, full.cached, comparison.cached]).toEqual([true, false, false]);
    expect(full.report('findings.json').filter(isMetric)).toHaveLength(3);
    expect(comparison.report('changed-metrics.json')).toEqual([
      {
        tool: 'structure',
        rule: 'function-structure',
        path: 'src/a.ts',
        symbol: 'long',
        identity: 'function:long:occurrence:1:lines',
        message: 'lines for long',
        metric: 'lines',
        baseValue: 90,
        headValue: 95,
        delta: 5,
      },
    ]);
  });
});
