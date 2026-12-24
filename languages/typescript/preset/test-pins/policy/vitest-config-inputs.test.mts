import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

const tree = scratchTrees('nitpicker-vitest-inputs-');
const CONFIG = new URL('../../defaults/vitest.quality.config.ts', import.meta.url).href;
const cwd = process.cwd();
const EMPTY = 'export default {};\n';

afterEach(() => {
  process.chdir(cwd);
  vi.unstubAllEnvs();
});

type ConfigModule = {
  layeredConfig: (root: string) => Promise<unknown>;
  assertVite: (module: unknown) => void;
  default: () => Promise<unknown>;
};

function isConfigModule(value: unknown): value is ConfigModule {
  return 'layeredConfig' in Object(value);
}

async function load(): Promise<ConfigModule> {
  vi.resetModules();
  const loaded: unknown = await import(CONFIG);
  if (!isConfigModule(loaded)) {
    throw new TypeError(`${CONFIG} is not the quality config`);
  }
  return loaded;
}

async function layered(root: string): Promise<unknown> {
  const { layeredConfig } = await load();
  process.chdir(root);
  return layeredConfig(root);
}

function policyFile(policy: string): string {
  return path.join(tree({ 'policy.json': policy }), 'policy.json');
}

function coverageExcludes(config: unknown): readonly unknown[] {
  return listOf(fieldOf(fieldOf(fieldOf(config, 'test'), 'coverage'), 'exclude'));
}

describe('the policy the quality config reads', () => {
  it.each([
    ['{ "layout": { "colocatedTests": true } }', ['src/**/test-support/**']],
    ['{}', []],
    ['null', []],
  ])('leaves test support out of coverage for %s', async (policy, expected) => {
    vi.stubEnv('NITPICKER_POLICY', policyFile(policy));

    const excludes = coverageExcludes(await layered(tree({})));

    expect(excludes.filter((glob) => String(glob).includes('test-support'))).toEqual(expected);
  });
});

describe('the project configs the quality config layers over', () => {
  it('takes a Vitest config file that a projects glob names', async () => {
    const root = tree({
      'vitest.config.mjs':
        "export default { test: { projects: ['packages/*/vitest.config.mjs'] } };\n",
      'packages/a/vitest.config.mjs': EMPTY,
    });

    const config = await layered(root);
    const projects = await Promise.all(listOf(fieldOf(fieldOf(config, 'test'), 'projects')));

    expect(
      projects.map((project) => path.relative(root, String(fieldOf(project, 'root')))),
    ).toEqual([path.join('packages', 'a')]);
  });

  it('lays the pins over a workspace config that has no test section', async () => {
    const root = tree({
      'package.json': '{ "workspaces": ["packages/*"] }',
      'vitest.config.mjs': EMPTY,
      'packages/a/package.json': '{}',
    });

    const config = await layered(path.join(root, 'packages/a'));

    expect(fieldOf(fieldOf(config, 'test'), 'maxWorkers')).toBe(4);
  });
});

describe('the timeout scope', () => {
  function scoped(limits: string) {
    vi.stubEnv('NITPICKER_TEST_TIMEOUT_SETUP', '/setup.mjs');
    vi.stubEnv('NITPICKER_TEST_TIMEOUT_LIMITS', limits);
  }

  it.each(['', 'null', '{ "hookTimeoutMs": 5 }'])('refuses the limits %j', async (limits) => {
    scoped(limits);

    await expect(layered(tree({}))).rejects.toThrow(
      new Error('Nitpicker test timeout settings are missing.'),
    );
  });

  it.each([
    ['{ "testTimeoutMs": 7, "hookTimeoutMs": 9 }', [7, 9]],
    ['{ "testTimeoutMs": 7 }', [7, 10_000]],
  ])('applies %s and keeps the setup files of the project', async (limits, timeouts) => {
    scoped(limits);
    const root = tree({
      'vitest.config.mjs': "export default { test: { setupFiles: ['./own.mjs'] } };\n",
    });

    const test = fieldOf(await layered(root), 'test');

    expect([
      fieldOf(test, 'testTimeout'),
      fieldOf(test, 'hookTimeout'),
      fieldOf(test, 'setupFiles'),
    ]).toEqual([...timeouts, ['/setup.mjs', './own.mjs']]);
  });
});

describe('the plugins of the project config', () => {
  const OWN = ['nitpicker-strip-coverage-ignore-hints', 'nitpicker-quality-config'];

  async function pluginNames(root: string): Promise<unknown[]> {
    const { default: config } = await load();
    process.chdir(root);
    return listOf(fieldOf(await config(), 'plugins')).map((plugin) => fieldOf(plugin, 'name'));
  }

  it.each([
    ['there is no config', {}, '.', []],
    ['the config has none', { 'vitest.config.mjs': EMPTY }, '.', []],
    [
      'the workspace config has one',
      {
        'package.json': '{ "workspaces": ["packages/*"] }',
        'vitest.config.mjs': "export default { plugins: [{ name: 'own' }] };\n",
      },
      'packages/a',
      ['own'],
    ],
  ])('are kept ahead of its own when %s', async (_name, files, folder, names) => {
    const root = tree(files);
    mkdirSync(path.join(root, folder), { recursive: true });
    writeFileSync(path.join(root, folder, 'index.mjs'), '');

    expect(await pluginNames(path.join(root, folder))).toEqual([...names, ...OWN]);
  });
});

describe('the mock pins', () => {
  it.each([
    ['', true],
    ['1', undefined],
  ])('pins restoreMocks when unpinned mocks are "%s": %s', async (unpinned, restoreMocks) => {
    vi.stubEnv('NITPICKER_INTERNAL_UNPINNED_MOCKS', unpinned);

    const config = await layered(tree({ 'vitest.config.mjs': EMPTY }));

    expect(fieldOf(fieldOf(config, 'test'), 'restoreMocks')).toBe(restoreMocks);
  });
});

describe('assertVite', () => {
  it('passes a Vite module and refuses anything else', async () => {
    const { assertVite } = await load();

    expect(() => {
      assertVite({ loadConfigFromFile: () => undefined });
    }).not.toThrow();
    expect(() => {
      assertVite({});
    }).toThrow(new Error('nitpicker found no Vite next to the Vitest this project installs.'));
  });
});
