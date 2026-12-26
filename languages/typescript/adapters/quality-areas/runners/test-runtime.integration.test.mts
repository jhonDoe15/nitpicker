import { mkdirSync, symlinkSync } from 'node:fs';
import path from 'node:path';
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

describe('a test of a sibling workspace package', () => {
  it('runs production code, by relative path or by package name', async () => {
    const project = createAnalyzerRunnerProject({
      name: 'runtime-sibling',
      analyzer: TEST_RUNTIME,
      analyzerFunction: 'analyzeTestRuntime',
      extraFiles: {
        'app/package.json': '{"name":"app","main":"src/a.ts"}',
        'app/src/a.ts': 'export function a() {}\n',
        'project/src/own.ts': 'export const own = 1;\n',
        'project/test/path.test.ts': "import { a } from '../../app/src/a';\na();\n",
        'project/test/name.test.ts': "import { a } from 'app';\na();\n",
        'project/test/none.test.ts': 'export {};\n',
        'exp/package.json':
          '{"name":"exp","exports":{".":"./src/index.ts","./wild/*":"./src/*.ts"}}',
        'exp/src/index.ts': 'export function b() {}\n',
        'project/test/exports.test.ts': "import { b } from 'exp';\nb();\n",
        'project/test/wildcard.test.ts': "import { b } from 'exp/wild/index';\nb();\n",
        'test-utils/package.json': '{"name":"test-utils","main":"src/index.ts"}',
        'test-utils/src/index.ts': 'export function c() {}\n',
        'project/test/utils.test.ts': "import { c } from 'test-utils';\nc();\n",
      },
    });
    mkdirSync(path.join(project.directory, 'project/node_modules'));
    for (const name of ['app', 'exp', 'test-utils']) {
      symlinkSync(`../../${name}`, path.join(project.directory, 'project/node_modules', name));
    }

    const findings = await inProject(
      { ...project, options: { ...project.options, policyRoot: process.cwd() } },
      runTestRuntime,
    );

    const reported = findings.filter(({ classification }) => classification === 'enforceable');
    expect(reported.map(({ path: file }) => file)).toEqual([
      'test/none.test.ts',
      'test/utils.test.ts',
    ]);
  });
});
