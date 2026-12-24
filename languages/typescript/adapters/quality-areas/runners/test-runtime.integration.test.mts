import { describe, expect, it } from 'vitest';
import {
  createAnalyzerRunnerProject,
  removeAnalyzerRunnerProject,
} from './test-support/analyzer-runner-project.mts';
import { runTestRuntime } from './repository.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';

const CRUISER = 'languages/typescript/preset/defaults/dependency-cruiser.config.mjs';
const TYPESCRIPT = 'languages/typescript/preset/defaults/tsconfig.quality.json';
const TEST_RUNTIME = 'languages/typescript/preset/test-runtime/analyze.mjs';

async function inProject<T>(
  project: ReturnType<typeof createAnalyzerRunnerProject>,
  run: (options: QualityAreaOptions) => Promise<T>,
): Promise<T> {
  try {
    return await run(project.options);
  } finally {
    removeAnalyzerRunnerProject(project.directory);
  }
}

describe('the test runtime of a change', () => {
  it.each([
    ["new Map([['a.test.ts', 'x']])", 'x'],
    ['new Map()', 'x'],
    ['({})', 'x'],
  ])('hashes the source text of a finding from %s', async (sources) => {
    const project = createAnalyzerRunnerProject({
      name: 'runtime',
      analyzer: TEST_RUNTIME,
      analyzerFunction: 'analyzeTestRuntime',
      extraFiles: {
        'project/a.test.ts': '',
        [`policy/${CRUISER}`]: 'export default {};\n',
        [`policy/${TYPESCRIPT}`]: '{}',
        [`policy/${TEST_RUNTIME}`]: [
          `export function loadModuleSources() { return ${sources}; }`,
          "export function analyzeTestRuntime() { return { findings: [{ category: 'c', test: 'a.test.ts' }] }; }",
        ].join('\n'),
      },
    });

    const findings = await inProject(project, runTestRuntime);

    expect(findings.map(({ path: file }) => file)).toEqual(['a.test.ts']);
  });
});
