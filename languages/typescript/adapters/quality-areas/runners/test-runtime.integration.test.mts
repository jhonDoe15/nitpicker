import { mkdirSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { createAnalyzerRunnerProject, inProject } from './test-support/analyzer-runner-project.mts';
import { findingsOf } from '../typed/tooling.mts';
import { testRuntimeReport } from './repository.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

describe('a test of a sibling workspace package', () => {
  it('runs production code, by relative path or by package name', async () => {
    const project = createAnalyzerRunnerProject({
      name: 'runtime-sibling',
      analyzer: 'unused.mjs',
      analyzerFunction: 'unused',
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

    const options = {
      ...project.options,
      analyzerName: 'test-runtime',
      policyRoot: process.cwd(),
    };
    const report: unknown = JSON.parse(await inProject({ ...project, options }, testRuntimeReport));
    const findings = findingsOf(fieldOf(report, 'findings'));

    const reported = findings.filter(({ classification }) => classification === 'enforceable');
    expect(reported.map(({ path: file }) => file)).toEqual([
      'test/none.test.ts',
      'test/utils.test.ts',
    ]);
  });
});
