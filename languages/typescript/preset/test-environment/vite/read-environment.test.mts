import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { readEnvironment } from '../read-environment.mts';

const { projectWith } = useTemporaryProjects('nitpicker-read-environment-');

const WORKING_VITE = [
  "import { pathToFileURL } from 'node:url';",
  'export async function loadConfigFromFile(_environment, file) {',
  '  return { config: (await import(pathToFileURL(file).href)).default };',
  '}',
].join('\n');
const INERT_VITE = 'export const version = 1;\n';

function manifest(fields: object): string {
  return JSON.stringify({ name: 'vite', ...fields });
}

function projectConfigured(config: string, files: Record<string, string> = {}): string {
  return projectWith({
    'vite.config.mjs': `export default ${config};\n`,
    'node_modules/vite/package.json': manifest({ main: './main.js' }),
    'node_modules/vite/main.js': WORKING_VITE,
    ...files,
  });
}

function read(root: string, resolveRoots: readonly string[] = [root]) {
  return readEnvironment({
    configFile: path.join(root, 'vite.config.mjs'),
    projectRoot: root,
    resolveRoots,
  });
}

describe('readEnvironment', () => {
  it('reads environments, aliases, test files and retry from the project config', async () => {
    const root = projectConfigured(
      "{ test: { environment: 'jsdom', include: ['a.test.ts'], exclude: ['b/**'], retry: 2 } }",
    );
    expect(await read(root)).toEqual({
      environments: { environment: 'jsdom', scopes: [], aliases: [] },
      testFiles: { include: ['a.test.ts'], exclude: ['b/**'] },
      retry: 2,
    });
  });

  it('serializes retry conditions and names the projects that retry', async () => {
    const root = projectConfigured(`{
      test: {
        retry: { count: 1, condition: /flaky/gu },
        projects: [
          { test: { name: 'unit', include: ['u/*.ts'], retry: { count: 3, condition: () => true } } },
          { test: { include: ['v/*.ts'], retry: 4 } },
          { test: { name: 'plain' } },
          'packages/*',
        ],
      },
    }`);
    const read1 = await read(root);
    expect(read1.retry).toEqual({ count: 1, condition: { source: 'flaky', flags: 'gu' } });
    expect(read1.projectRetries).toEqual([
      { name: 'unit', retry: { count: 3, condition: { type: 'function' } } },
      { name: '#2', retry: 4 },
    ]);
  });

  it.each([
    ['no retry', 'undefined', undefined],
    ['a null retry', 'null', null],
    ['a retry without a condition', '{ count: 2 }', { count: 2 }],
    ['a numeric retry', '5', 5],
  ])('passes %s through unchanged', async (_name, retry, expected) => {
    const root = projectConfigured(`{ test: { retry: ${retry} } }`);
    expect((await read(root)).retry).toEqual(expected);
  });

  it('reports an empty set of test files for a config without a test section', async () => {
    const root = projectConfigured('{}');
    expect((await read(root)).testFiles).toEqual({ include: [], exclude: [] });
  });

  it.each([
    ['a string', "'packages/*'"],
    ['a project without test options', '{ root: "x" }'],
    ['a project with unreadable test options', '{ test: 1 }'],
    ['a project outside the root', "{ test: { dir: '../x', include: ['*.ts'] } }"],
    ['a project with a computed directory', '{ test: { dir: 1, include: ["*.ts"] } }'],
  ])('ignores the test files of %s', async (_name, project) => {
    const root = projectConfigured(`{ test: { projects: [${project}] } }`);
    expect((await read(root)).testFiles).toEqual({ include: [], exclude: [] });
  });

  it('prefixes the test files of a project and ignores non-text patterns', async () => {
    const root = projectConfigured(
      "{ test: { include: [1], projects: [{ test: { dir: 'p', include: ['*.ts'], exclude: ['x/**'] } }] } }",
    );
    expect((await read(root)).testFiles).toEqual({ include: ['p/*.ts'], exclude: ['p/x/**'] });
  });

  it('loads the vite installed beside vitest before the one at the project root', async () => {
    const root = projectWith({
      'vite.config.mjs': 'export default {};\n',
      'node_modules/vite/package.json': manifest({ main: './main.js' }),
      'node_modules/vite/main.js': INERT_VITE,
      'node_modules/vitest/package.json': '{"name":"vitest"}',
      'node_modules/vitest/node_modules/vite/package.json': manifest({ main: './main.js' }),
      'node_modules/vitest/node_modules/vite/main.js': WORKING_VITE,
    });
    expect((await read(root)).testFiles).toEqual({ include: [], exclude: [] });
  });

  it('falls back to the vite at the project root when vitest has none beside it', async () => {
    const root = projectConfigured('{}', {
      'node_modules/vitest/package.json': '{"name":"vitest"}',
    });
    expect((await read(root)).testFiles).toEqual({ include: [], exclude: [] });
  });

  it.each([
    ['an exports string', { exports: { '.': './e.js' } }],
    ['an exports import string', { exports: { '.': { import: './e.js' } } }],
    ['an exports import default', { exports: { '.': { import: { default: './e.js' } } } }],
    ['an exports default', { exports: { '.': { default: './e.js' } } }],
    ['a module field', { module: './e.js' }],
    ['a main field', { main: './e.js' }],
  ])('finds the vite entry from %s', async (_name, fields) => {
    const root = projectWith({
      'vite.config.mjs': 'export default {};\n',
      'node_modules/vite/package.json': manifest(fields),
      'node_modules/vite/e.js': WORKING_VITE,
    });
    expect((await read(root)).retry).toBeUndefined();
  });

  it('falls back to index.js when the manifest names no entry', async () => {
    const root = projectWith({
      'vite.config.mjs': 'export default {};\n',
      'node_modules/vite/package.json': manifest({}),
      'node_modules/vite/index.js': WORKING_VITE,
    });
    expect((await read(root)).retry).toBeUndefined();
  });

  it('tries each resolve root until one has a vite', async () => {
    const empty = projectWith({ 'package.json': '{}' });
    const root = projectConfigured('{}');
    expect((await read(root, [empty, root])).retry).toBeUndefined();
  });

  it('names every root it failed on when no vite can be loaded', async () => {
    const first = projectWith({ 'vite.config.mjs': 'export default {};\n' });
    const second = projectWith({
      'node_modules/vite/package.json': manifest({ main: './gone.js' }),
    });
    await expect(read(first, [first, second])).rejects.toThrow(
      new RegExp(
        `^vite could not be resolved from the project \\(vite is not installed at or above ${first}`,
        'u',
      ),
    );
  });

  it('refuses a vite without loadConfigFromFile', async () => {
    const root = projectConfigured('{}', { 'node_modules/vite/main.js': INERT_VITE });
    await expect(read(root)).rejects.toThrow('vite does not export loadConfigFromFile');
  });
});
