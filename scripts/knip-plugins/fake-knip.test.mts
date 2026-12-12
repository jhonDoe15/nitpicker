import { createHash } from 'node:crypto';
import { cpSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { pluginTable } from './plugin-table.mts';
import { scriptTable } from './script-table.mts';

const knip = vi.hoisted(() => {
  const state: { main: string } = { main: '' };
  return state;
});

vi.mock('node:module', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:module')>();
  return Object.assign({}, actual, { createRequire: () => ({ resolve: () => knip.main }) });
});

const PLUGINS = `
const enablers = ['alpha-dependency', /^beta/u];
function hasDependency(dependencies, names) {
  return names.some((name) => typeof name === 'string' && dependencies.has(name));
}
export const Plugins = {
  alpha: {
    title: 'Alpha',
    enablers,
    isEnabled: ({ dependencies }) => hasDependency(dependencies, enablers),
    config: () => 1,
    packageJsonPath: () => 'x',
  },
  beta: { title: 'Beta', enablers: ['beta'], isEnabled: () => true, entry: ['b.js'] },
  gamma: { title: 'Gamma', enablers: 'gamma', config: ['g.json'], packageJsonPath: 'gamma' },
  delta: 5,
};
`;

const NO_COMMANDS = 'export {};\n';
const ARGS = `
export const pluginArgsMap = new Map([
  ['tool', ['tool-plugin', {
    positional: true,
    resolve: ['a'],
    alias: { x: 'y', z: ['p', 'q'] },
    config: [['--c', () => 1], '--d'],
    args: () => 1,
    fromArgs: ['q'],
  }]],
  ['other', ['other-plugin', { config: true, fromArgs: () => 2, binaries: [] }]],
]);
`;

const roots: string[] = [];
const template = path.join(
  path.dirname(path.dirname(import.meta.dirname)),
  'node_modules/knip/dist',
);

function digestOf(text: string): string {
  return createHash('sha256').update(text).digest('hex').slice(0, 16);
}

function distWith(files: Readonly<Record<string, string>>): string {
  const dist = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-fake-knip-')), 'dist');
  roots.push(path.dirname(dist));
  cpSync(template, dist, { recursive: true });
  for (const [file, text] of Object.entries(files)) {
    writeFileSync(path.join(dist, file), text);
  }
  knip.main = path.join(dist, 'index.js');
  return dist;
}

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('the plugin table of a knip', () => {
  it('lists each plugin with the way it is enabled, and reads a plugin that is no object as empty', async () => {
    distWith({ 'plugins/index.js': PLUGINS });

    const rows = await pluginTable();

    expect(rows.map(({ name, enable, enablers }) => [name, enable, enablers])).toEqual([
      ['alpha', 'dependencies', ['alpha-dependency', { regex: '^beta', flags: 'u' }]],
      ['beta', 'beta', ['beta']],
      ['gamma', 'never', []],
      ['delta', 'never', []],
    ]);
    expect(
      rows.map(({ config, packageJsonPath, title }) => [config, packageJsonPath, title]),
    ).toEqual([
      [['<function>'], '<function>', 'Alpha'],
      [[], null, 'Beta'],
      [['g.json'], 'gamma', 'Gamma'],
      [[], null, 'undefined'],
    ]);
  });

  it('reports a knip without a plugins table', async () => {
    const dist = distWith({ 'plugins/index.js': 'export const Other = {};\n' });

    await expect(pluginTable()).rejects.toThrow(
      `${pathToFileURL(path.join(dist, 'plugins', 'index.js')).href} exports no Plugins table`,
    );
  });
});

describe('the script table of a knip', () => {
  it('lists the script args of each binary and reads a resolver without commands as empty', async () => {
    distWith({ 'plugins.js': ARGS, 'binaries/resolvers/nub.js': NO_COMMANDS });

    const table = await scriptTable();

    expect(table.managerCommands['nub']).toEqual([]);
    expect(table.binaries['tool']).toEqual({
      plugin: 'tool-plugin',
      positional: true,
      nodeImportArgs: false,
      resolve: ['a'],
      boolean: [],
      string: [],
      alias: [
        ['x', ['y']],
        ['z', ['p', 'q']],
      ],
      config: [['--c', `fn:${digestOf('() => 1')}`], '--d'],
      args: `fn:${digestOf('() => 1')}`,
      fromArgs: ['q'],
      resolveInputs: null,
    });
    expect(table.binaries['other']).toEqual({
      plugin: 'other-plugin',
      positional: false,
      nodeImportArgs: false,
      resolve: [],
      boolean: [],
      string: [],
      alias: [],
      config: true,
      args: null,
      fromArgs: `fn:${digestOf('() => 2')}`,
      resolveInputs: null,
    });
  });

  it('reports a knip folder that is not normalised, whose files could lie outside the package', async () => {
    const dist = distWith({ 'plugins.js': ARGS });
    knip.main = `${dist}/../dist/index.js`;

    await expect(scriptTable()).rejects.toThrow(
      'binaries/resolvers/pnpm.js is outside the knip package',
    );
  });

  it('reports a knip without a script args map', async () => {
    distWith({ 'plugins.js': 'export const Other = 1;\n' });

    await expect(scriptTable()).rejects.toThrow('knip exports no pluginArgsMap');
  });

  it('reports an entry of the map that is malformed', async () => {
    distWith({ 'plugins.js': "export const pluginArgsMap = new Map([['tool', ['plugin']]]);\n" });

    await expect(scriptTable()).rejects.toThrow('knip has a malformed script args entry for tool');
  });

  it('reports script args the table does not read', async () => {
    distWith({
      'plugins.js':
        "export const pluginArgsMap = new Map([['tool', ['plugin', { extra: 1, more: 2 }]]]);\n",
    });

    await expect(scriptTable()).rejects.toThrow(
      'knip plugin plugin has script args this table does not read: extra, more',
    );
  });
});
