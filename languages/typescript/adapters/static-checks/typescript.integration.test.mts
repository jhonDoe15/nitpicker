import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { writeFileTree } from '../test-support/file-tree.mts';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import { runTypecheck } from './typescript.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

function typecheck(policyRoot: string, projectRoot: string) {
  return runTypecheck({
    analyzerName: 'typecheck',
    kind: 'typecheck',
    projectRoot,
    policyRoot,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: PACKAGE_ROOT,
    configRelativePath: 'tsconfig.quality.json',
    ignoreRelativePath: undefined,
    includeOnly: undefined,
    exclude: undefined,
    patterns: [],
    environment: process.env,
  });
}

describe('the type check of a config that extends a file without its extension', () => {
  it('reports a config error against no file of the project', async () => {
    const policyRoot = temporaryDirectory('nitpicker-typecheck-policy-');
    const projectRoot = temporaryDirectory('nitpicker-typecheck-project-');
    writeFileTree(policyRoot, {
      'tsconfig.quality.json':
        '{"extends":"./base","compilerOptions":{"isolatedDeclarations":true},"include":["src"]}',
    });
    writeFileTree(projectRoot, { 'base.json': '{}', 'src/a.ts': 'export const a = 1;\n' });

    const findings = await typecheck(policyRoot, projectRoot);

    expect(findings.map(({ path: file, rule }) => [file, rule])).toEqual([
      ['tsconfig.quality.json', 'TS5069'],
    ]);
  });
});

describe('the type check of a broken JSON module outside the project', () => {
  it('reports it against no file of the project', async () => {
    const policyRoot = temporaryDirectory('nitpicker-typecheck-policy-');
    const parent = temporaryDirectory('nitpicker-typecheck-parent-');
    writeFileTree(policyRoot, {
      'tsconfig.quality.json':
        '{"compilerOptions":{"resolveJsonModule":true,"noEmit":true},"include":["src"]}',
    });
    writeFileTree(parent, {
      'outside.json': '{"a": }',
      'project/src/a.ts': "import data from '../../outside.json';\nexport const a = data;\n",
    });

    const findings = await typecheck(policyRoot, path.join(parent, 'project'));

    expect(findings.map(({ path: file, rule }) => [file, rule])).toEqual([
      ['tsconfig.quality.json', 'TS1328'],
      ['tsconfig.quality.json', 'TS1109'],
    ]);
  });
});
