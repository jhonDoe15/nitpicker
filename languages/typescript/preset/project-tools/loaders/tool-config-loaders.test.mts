import nodeModule, { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { loadToolConfig } from '../config-loader.mts';
import { loadDependencyCruiserConfig } from '../dependency-cruiser-loader.mts';
import { toolFunction } from '../typed/tool-modules.mts';

const tree = scratchTrees('nitpicker-tool-loaders-');
const cwd = process.cwd();
const hooks = nodeModule.registerHooks;
const installed: ReturnType<typeof hooks>[] = [];
const LOADER = { default: () => ({ forbidden: [] }) };

beforeEach(() => {
  Reflect.set(nodeModule, 'registerHooks', (options: Parameters<typeof hooks>[0]) => {
    const hook = hooks(options);
    installed.push(hook);
    return hook;
  });
});

afterEach(() => {
  process.chdir(cwd);
  Reflect.set(nodeModule, 'registerHooks', hooks);
  for (const hook of installed.splice(0)) {
    hook.deregister();
  }
});

function load(root: string, file = '.dependency-cruiser.json') {
  process.chdir(root);
  return loadDependencyCruiserConfig(LOADER, path.join(root, file));
}

function isLoader(value: unknown): value is () => Promise<unknown> {
  return typeof value === 'function';
}

describe('a tool config', () => {
  it.each(['{ "entry": ["a.ts"] }', 'null'])('is read from the knip file %s', async (text) => {
    const file = path.join(tree({ 'knip.json': text }), 'knip.json');

    expect(await loadToolConfig('knip', file)).toEqual(text === 'null' ? {} : { entry: ['a.ts'] });
  });

  it('is refused for a tool that has no loader', async () => {
    await expect(loadToolConfig('other', 'x.json')).rejects.toThrow(
      new Error('No config loader for other'),
    );
  });

  it('needs the loader module to export the function', () => {
    expect(() => toolFunction({}, 'default')).toThrow(
      new TypeError('The tool module does not export default'),
    );
  });
});

describe('the dependency-cruiser config of a project', () => {
  it('follows local extends once each, in a cycle too', async () => {
    const root = tree({
      '.dependency-cruiser.json': '{ "extends": ["./base", "./absent", "a-package"] }',
      'base.json': JSON.stringify({ extends: './.dependency-cruiser.json' }),
    });

    expect(await load(root)).toEqual({ forbidden: [] });
  });

  it('reads no extends from a config that is not an object', async () => {
    const root = tree({ '.dependency-cruiser.json': 'null' });

    expect(await load(root)).toEqual({ forbidden: [] });
  });

  it('refuses a config that extends a file outside the project', async () => {
    const outside = path.join(tree({ 'shared.json': '{}' }), 'shared.json');
    const target = pathToFileURL(outside).href;
    const root = tree({ '.dependency-cruiser.json': JSON.stringify({ extends: target }) });

    await expect(load(root)).rejects.toThrow(
      new Error(`"extends": "${target}" in .dependency-cruiser.json is outside the project`),
    );
  });

  it('keeps the local imports of project files inside the project', async () => {
    const outer = tree({
      'shared.cjs': '',
      'project/.dependency-cruiser.json': '{}',
      'project/inside.cjs': '',
      'project/main.cjs': '',
      'project/data.cjs': `module.exports = () => import('data:text/javascript,import "node:path";');\n`,
    });
    const root = path.join(outer, 'project');
    await load(root);
    const fromProject = createRequire(path.join(root, 'main.cjs'));
    const fromOutside = createRequire(path.join(outer, 'other.cjs'));

    expect(fromProject('./inside.cjs')).toEqual({});
    expect(fromProject('node:path')).toBe(path);
    expect(fromOutside('./shared.cjs')).toEqual({});
    const imported: unknown = fromProject('./data.cjs');

    const loaded: unknown = await (isLoader(imported) ? imported() : imported);
    expect(Object.prototype.toString.call(loaded)).toBe('[object Module]');
    expect(() => {
      fromProject('../shared.cjs');
    }).toThrow(new Error('../shared.cjs in main.cjs is outside the project'));
  });

  it('loads without containing imports when Node has no resolve hooks', async () => {
    Reflect.set(nodeModule, 'registerHooks', undefined);

    expect(await load(tree({ '.dependency-cruiser.json': '{}' }))).toEqual({ forbidden: [] });
  });
});
