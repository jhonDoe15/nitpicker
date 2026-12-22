import { afterEach, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { loadPackages } from '../../unused-api/workspace/packages.mts';
import { createProject, removeProject } from '../test-support/project.mts';
import { readLayout } from '../typed/views.mts';
import { withModelDepth } from './model-facts.mts';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    removeProject(folder);
  }
});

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
