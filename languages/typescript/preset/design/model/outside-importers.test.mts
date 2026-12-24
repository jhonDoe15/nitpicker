import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { createProject, removeProject } from '../test-support/project.mts';
import { loadPackages, readLayout } from '../typed/views.mts';
import { outsideImporters } from './outside-importers.mts';

const PRIVATE = { version: '1.0.0', private: true };
const CONFIG = { compilerOptions: { strict: true }, include: ['src'] };

let workspace: string;

beforeAll(() => {
  workspace = createProject({
    manifest: { name: 'root', private: true, workspaces: ['packages/*'] },
    files: {
      'packages/lib/package.json': { ...PRIVATE, name: '@x/lib' },
      'packages/lib/tsconfig.json': CONFIG,
      'packages/lib/src/deep.ts': 'export function deep(limit = 3) { return { limit }; }\n',
      'packages/app/package.json': { ...PRIVATE, name: '@x/app' },
      'packages/app/src/named.ts': "import { deep } from '@x/lib/src/deep';\ndeep(4);\n",
      'packages/app/src/relative.ts': "import { deep } from '../../lib/src/deep.js';\ndeep(4);\n",
      'packages/app/src/other.ts': "import { join } from 'node:path';\njoin('a');\n",
    },
  });
});

afterAll(() => {
  removeProject(workspace);
});

describe('outsideImporters', () => {
  it('lists the files of other packages that import this one by any path', () => {
    const projectRoot = path.join(workspace, 'packages/lib');
    const layout = readLayout({});
    const found = outsideImporters({
      projectRoot,
      configPath: path.join(projectRoot, 'tsconfig.json'),
      layout,
      packagesInfo: loadPackages(projectRoot, layout),
      environment: process.env,
    });
    expect(found.map((file) => path.relative(workspace, file)).toSorted()).toEqual([
      'packages/app/src/named.ts',
      'packages/app/src/relative.ts',
    ]);
  });
});
