import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import type { PackagesInfo } from '../../unused-api/workspace/workspace-types.mts';
import { fieldOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { loadPackages } from '../../unused-api/workspace/packages.mts';
import { createProject, removeProject } from '../test-support/project.mts';
import { readLayout } from '../../head-policy.mts';
import { withModelDepth } from './model-facts.mts';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    removeProject(folder);
  }
});

const BODY = 'export const read = (key: string) => key.trim();\n';

const FORWARDS = ['load', 'store', 'all', 'forget', 'count', 'find']
  .map((name) => `export const ${name} = (key: string) => read(key);`)
  .join('\n');

it.runIf(findEngine(process.env) !== undefined)(
  'judges a built workspace library by its source entry, not by every file behind it',
  () => {
    const root = createProject({
      manifest: { name: 'root', private: true, workspaces: ['packages/*'] },
      files: {
        'packages/lib/package.json': '{ "name": "lib", "exports": { ".": "./dist/index.js" } }',
        'packages/lib/dist/index.js': 'export {};\n',
        'packages/lib/src/index.ts': 'export const only = () => 1;\n',
        'packages/lib/src/internal/wires.ts': `import { read } from './read';\n${FORWARDS}\n`,
        'packages/lib/src/internal/read.ts': 'export const read = (key: string) => key.trim();\n',
      },
    });
    folders.push(root);
    const layout = readLayout({});
    const files = ['index.ts', 'internal/wires.ts', 'internal/read.ts'].map(
      (file) => `packages/lib/src/${file}`,
    );
    const facts = withModelDepth(
      { modules: files.map((file) => ({ file, role: 'production' })), types: [], callables: [] },
      {
        projectRoot: root,
        packagesInfo: loadPackages(root, layout),
        layout,
        environment: process.env,
      },
    );

    expect(facts.depth).toEqual([
      {
        package: 'lib',
        file: 'packages/lib/src/index.ts',
        line: 1,
        files: 3,
        interfaceMembers: 1,
        interface: 1,
        implementation: 8,
        bodies: 8,
        thinBodies: 8,
        passThroughs: 6,
        depth: 8,
        shallow: false,
      },
    ]);
  },
);

const ENGINE_PRESENT = findEngine(process.env) !== undefined;

function modelOf(root: string, packagesInfo: PackagesInfo, files: readonly string[]) {
  const layout = readLayout({});
  return withModelDepth(
    { modules: files.map((file) => ({ file, role: 'production' })), types: [], callables: [] },
    { projectRoot: root, packagesInfo, layout, environment: process.env },
  ).depth?.map((row) => ({
    name: textOf(fieldOf(row, 'package')),
    file: textOf(fieldOf(row, 'file')),
    count: numberOr(fieldOf(row, 'files'), 0),
  }));
}

it.runIf(ENGINE_PRESENT)('judges a workspace library whose exports name a source file', () => {
  const root = createProject({
    manifest: { name: 'root', private: true, workspaces: ['packages/*'] },
    files: {
      'packages/lib/package.json': '{ "name": "lib", "exports": { ".": "./src/index.ts" } }',
      'packages/lib/src/index.ts': BODY,
      'packages/other/package.json': '{ "name": "other" }',
      'packages/other/src/index.ts': BODY,
    },
  });
  folders.push(root);
  const files = ['lib', 'other'].map((name) => `packages/${name}/src/index.ts`);

  expect(modelOf(root, loadPackages(root, readLayout({})), files)).toEqual([
    { name: 'lib', file: 'packages/lib/src/index.ts', count: 1 },
    { name: 'other', file: 'packages/other/src/index.ts', count: 1 },
  ]);
});

it.runIf(ENGINE_PRESENT)('leaves out a workspace package that lives outside the project', () => {
  const root = createProject({ files: { 'src/index.ts': BODY } });
  folders.push(root);
  const entry = (name: string, dir: string) => ({
    name,
    dir,
    manifest: { name },
    published: false,
  });
  const packagesInfo: PackagesInfo = {
    packages: [entry('outside', path.join(root, '..', 'outside')), entry('inside', root)],
    packageOf: () => undefined,
  };

  expect(modelOf(root, packagesInfo, ['src/index.ts'])).toEqual([
    { name: 'inside', file: 'src/index.ts', count: 1 },
  ]);
});

it.runIf(ENGINE_PRESENT)('judges the folders of a project with a single package', () => {
  const root = createProject({ files: { 'src/index.ts': BODY } });
  folders.push(root);

  expect(modelOf(root, loadPackages(root, readLayout({})), ['src/index.ts'])).toEqual([
    { name: 'src/', file: 'src/index.ts', count: 1 },
  ]);
});
