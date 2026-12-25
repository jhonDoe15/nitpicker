import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { createProject, removeProject } from '../test-support/project.mts';
import { loadPackages } from '../../unused-api/workspace/packages.mts';
import { readLayout } from '../../head-policy.mts';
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
      'packages/app/src/page.vue':
        "<script setup>\nimport { deep } from '../../lib/src/deep.js';\ndeep(4);\n</script>\n",
      'packages/app/index.html': '<script type="module">import "../lib/src/deep.js";</script>\n',
      'packages/web/package.json': { ...PRIVATE, name: '@x/web' },
      'packages/web/tsconfig.json': {
        compilerOptions: { paths: { '@deep/*': ['../lib/src/*'] } },
      },
      'packages/web/src/alias.ts': "import { deep } from '@deep/deep';\ndeep(4);\n",
      'scripts/build.ts': "import { deep } from '../packages/lib/src/deep.js';\ndeep(4);\n",
      'scripts/other.ts': 'export const other = 1;\n',
      'packages/app/src/other.ts': "import { join } from 'node:path';\njoin('a');\n",
    },
  });
});

afterAll(() => {
  removeProject(workspace);
});

describe('outsideImporters', () => {
  it('lists the scripts, components and pages outside the package that import it by any path', () => {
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
      'packages/app/index.html',
      'packages/app/src/named.ts',
      'packages/app/src/page.vue',
      'packages/app/src/relative.ts',
      'packages/web/src/alias.ts',
      'scripts/build.ts',
    ]);
  });
});
