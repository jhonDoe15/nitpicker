import { describe, expect, it } from 'vitest';
import { hash } from '../../../../../shared/rules/finding-parts.mts';
import { createAnalyzerRunnerProject, inProject } from './test-support/analyzer-runner-project.mts';
import { runTestRuntime } from './repository.mts';

const CRUISER = 'languages/typescript/preset/defaults/dependency-cruiser.config.mjs';
const TYPESCRIPT = 'languages/typescript/preset/defaults/tsconfig.quality.json';
const TEST_RUNTIME = 'languages/typescript/preset/test-runtime/analyze.mjs';

describe('the test runtime of a change', () => {
  it.each([
    ["new Map([['a.test.ts', 'x']])", 'x'],
    ["new Map([['b.test.ts', 'x'], ['a.test.ts', 'y']])", 'y'],
    ['new Map()', ''],
    ["({ 'a.test.ts': 'z' })", ''],
  ])('hashes the source text of a finding from %s', async (sources, hashed) => {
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

    expect(findings.map(({ path: file, identity }) => [file, identity])).toEqual([
      ['a.test.ts', `test:a.test.ts:source:${hash(hashed)}`],
    ]);
  });
});
