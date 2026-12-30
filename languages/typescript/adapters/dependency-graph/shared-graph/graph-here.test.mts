import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { stripVTControlCharacters } from 'node:util';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import type { GraphEntryRequest } from '../cruiser/cruiser-process.mts';
import { builtGraphText } from './graph-build.mts';
import { graphRunInProcess } from './graph-here.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-graph-here-')));

writeFileTree(root, {
  'package.json': '{"name":"p","type":"module"}\n',
  'src/a.ts': "import { b } from './b';\nexport const a = b;\n",
  'src/b.ts': 'export const b = 1;\n',
  'plain.mjs': 'export default { options: {} };\n',
  'chatty.mjs':
    "process.stdout.write('a line of the config\\n');\nexport default { options: {} };\n",
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function request(config: string, patterns = ['src']): GraphEntryRequest {
  return {
    cruiser: path.join(PACKAGE_ROOT, 'node_modules', 'dependency-cruiser'),
    projectRoot: root,
    patterns,
    config: path.join(root, config),
  };
}

describe('a graph built in the process that asks for it', () => {
  it('is the graph a child builds, and leaves the working folder as it was', async () => {
    const folder = process.cwd();
    const spawned = await builtGraphText(request('plain.mjs'), () => Promise.resolve(undefined));

    expect(await graphRunInProcess(request('plain.mjs'))).toEqual({
      status: 0,
      signal: undefined,
      stdout: spawned,
      stderr:
        'dependency-cruiser makes the import graph itself: preserveSymlinks other than true\n',
    });
    expect(process.cwd()).toBe(folder);
  });

  it('reports a failure as a child does', async () => {
    const run = await graphRunInProcess(request('plain.mjs', ['missing']));

    expect({ ...run, stderr: stripVTControlCharacters(run.stderr) }).toEqual({
      status: 1,
      signal: undefined,
      stdout: '',
      stderr: "\n  ERROR: Can't open 'missing' for reading. Does it exist?\n\n",
    });
  });

  it('keeps what a config prints with the graph, as the output of a child does', async () => {
    const run = await graphRunInProcess(request('chatty.mjs'));

    expect(run.stdout.split('\n')[0]).toBe('a line of the config');
  });
});
