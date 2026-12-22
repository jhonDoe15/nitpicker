import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { loadPackages } from '../../unused-api/workspace/packages.mts';
import { readLayout } from '../typed/views.mts';
import { withModelDepth } from './model-facts.mts';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function project(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-model-facts-'));
  folders.push(root);
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.join(root, path.dirname(file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  return root;
}

const FORWARDS = ['load', 'store', 'all', 'forget', 'count', 'find']
  .map((name) => `export const ${name} = (key: string) => read(key);`)
  .join('\n');

it.runIf(findEngine(process.env) !== undefined)(
  'judges a built workspace library by its source entry, not by every file behind it',
  () => {
    const root = project({
      'package.json': '{ "name": "root", "private": true, "workspaces": ["packages/*"] }',
      'packages/lib/package.json': '{ "name": "lib", "exports": { ".": "./dist/index.js" } }',
      'packages/lib/dist/index.js': 'export {};\n',
      'packages/lib/src/index.ts': 'export const only = () => 1;\n',
      'packages/lib/src/internal/wires.ts': `import { read } from './read';\n${FORWARDS}\n`,
      'packages/lib/src/internal/read.ts': 'export const read = (key: string) => key.trim();\n',
    });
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

    expect(facts.depth).toMatchObject([{ package: 'lib', interfaceMembers: 1, shallow: false }]);
  },
);
