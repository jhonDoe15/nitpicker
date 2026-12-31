import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { SIBLING_IMPORTS_VARIABLE } from '../../../../../../shared/processes/sibling-imports/sibling-imports-folder.mts';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { siblingImportEntries } from './sibling-entries.mts';

vi.mock('node:child_process', async (original) => ({
  ...(await original<typeof import('node:child_process')>()),
  spawnSync: vi.fn(),
}));

const root = mkdtempSync(path.join(tmpdir(), 'sibling-entries-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const ANY = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const LAYOUT = { excludedGlobs: [], sourceRoots: ['.', 'src'] };

function workspaceWith(files: Readonly<Record<string, unknown>>): string {
  const folder = mkdtempSync(path.join(root, 'workspace-'));
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(folder, name)), { recursive: true });
    writeFileSync(
      path.join(folder, name),
      typeof content === 'string' ? content : JSON.stringify(content),
    );
  }
  return folder;
}

function noSignal() {
  const none = parseJson('null');
  if (none !== null) {
    throw new TypeError('Expected null');
  }
  return none;
}

function gitAnswers(result: { status: number; stdout: string }): void {
  vi.mocked(spawnSync).mockReturnValue({
    ...result,
    pid: 0,
    output: [],
    stderr: '',
    signal: noSignal(),
  });
}

const PACKAGES = {
  'package.json': { name: 'repo', private: true, workspaces: ['packages/*', 'apps/*'] },
  'packages/lib/package.json': { name: '@acme/lib' },
  'apps/web/package.json': { name: '@acme/web' },
};

function imports(...specifiers: readonly string[]): string {
  return specifiers.map((specifier) => `import '${specifier}';`).join('\n');
}

beforeEach(() => {
  vi.mocked(spawnSync).mockClear();
  gitAnswers({ status: 128, stdout: '' });
});

describe('entries imported by sibling workspace packages', () => {
  it('are none for a project that is not in a workspace of several packages', () => {
    const alone = workspaceWith({ 'package.json': { name: 'alone' } });

    expect(siblingImportEntries(alone, LAYOUT)).toEqual([]);
  });

  it('are none when the workspace root is the project itself', () => {
    const folder = workspaceWith(PACKAGES);

    expect(siblingImportEntries(folder, LAYOUT)).toEqual([]);
  });

  it('are none when the project has no sibling package', () => {
    const folder = workspaceWith({
      'package.json': { name: 'repo', private: true, workspaces: ['packages/*'] },
      'packages/lib/package.json': { name: '@acme/lib' },
    });

    expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT)).toEqual([]);
  });

  it('are read from the files the siblings hold when git cannot list them', () => {
    const folder = workspaceWith({
      ...PACKAGES,
      'apps/web/page.ts': imports('@acme/lib/fetch', '@acme/lib/fetch', '@acme/lib/hooks.ts'),
      'apps/web/unrelated.ts': 'export const none = 1;\n',
      'apps/web/page.test.ts': imports('@acme/lib/test-only'),
      'apps/web/node_modules/dep/index.ts': imports('@acme/lib/skipped'),
    });

    expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT)).toEqual([
      `fetch.${ANY}`,
      `fetch/index.${ANY}`,
      `src/fetch.${ANY}`,
      `src/fetch/index.${ANY}`,
      'hooks.ts',
      'src/hooks.ts',
    ]);
  });

  it('skip subpaths that leave the package or name a pattern', () => {
    const folder = workspaceWith({
      ...PACKAGES,
      'apps/web/page.ts': imports('@acme/lib/../escape', '@acme/lib/glob/*'),
    });

    expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT)).toEqual([]);
  });

  it('are read from what git finds in the sibling sources', () => {
    const folder = workspaceWith(PACKAGES);
    gitAnswers({
      status: 0,
      stdout: [
        `apps/web/page.ts\0'@acme/lib/found'`,
        `apps/web/page.test.ts\0'@acme/lib/in-test'`,
        `apps/web/notes.md\0'@acme/lib/in-notes'`,
        'no separator',
      ].join('\n'),
    });

    expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT)).toEqual([
      `found.${ANY}`,
      `found/index.${ANY}`,
      `src/found.${ANY}`,
      `src/found/index.${ANY}`,
    ]);
  });

  it('use the outermost package as the workspace root when packages are nested', () => {
    const folder = workspaceWith({
      ...PACKAGES,
      'package.json': {
        name: 'repo',
        private: true,
        workspaces: ['packages/*', 'packages/group/lib', 'apps/*'],
      },
      'packages/group/package.json': { name: '@acme/group' },
      'packages/group/lib/package.json': { name: '@acme/group-lib' },
      'apps/web/page.ts': imports('@acme/group-lib/entry'),
    });

    expect(siblingImportEntries(path.join(folder, 'packages/group/lib'), LAYOUT)).toEqual([
      `entry.${ANY}`,
      `entry/index.${ANY}`,
      `src/entry.${ANY}`,
      `src/entry/index.${ANY}`,
    ]);
  });

  it('run git grep once across all packages when the run folder is shared', () => {
    const folder = workspaceWith({
      ...PACKAGES,
      'packages/core/package.json': { name: '@acme/core' },
    });
    const cacheDir = mkdtempSync(path.join(root, 'shared-'));
    const environment = { [SIBLING_IMPORTS_VARIABLE]: cacheDir };
    gitAnswers({
      status: 0,
      stdout: [
        `apps/web/page.ts\0import '@acme/lib/found';`,
        `packages/lib/index.ts\0import '@acme/core/helper';`,
      ].join('\n'),
    });

    expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT, environment)).toEqual([
      `found.${ANY}`,
      `found/index.${ANY}`,
      `src/found.${ANY}`,
      `src/found/index.${ANY}`,
    ]);
    expect(siblingImportEntries(path.join(folder, 'packages/core'), LAYOUT, environment)).toEqual([
      `helper.${ANY}`,
      `helper/index.${ANY}`,
      `src/helper.${ANY}`,
      `src/helper/index.${ANY}`,
    ]);
    expect(siblingImportEntries(path.join(folder, 'apps/web'), LAYOUT, environment)).toEqual([]);
    expect(vi.mocked(spawnSync)).toHaveBeenCalledTimes(1);
    const [, gitArgs] = vi.mocked(spawnSync).mock.calls[0] ?? [];
    expect(gitArgs).toEqual([
      '--literal-pathspecs',
      'grep',
      '--no-color',
      '--no-full-name',
      '-I',
      '-z',
      '-F',
      '-f',
      expect.any(String),
      '--',
      'apps/web',
      'packages/core',
      'packages/lib',
    ]);
  });

  it('fall back to scanning files when git fails even with a shared run folder', () => {
    const folder = workspaceWith({
      ...PACKAGES,
      'apps/web/page.ts': imports('@acme/lib/fallback'),
    });
    const cacheDir = mkdtempSync(path.join(root, 'shared-fail-'));

    expect(
      siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT, {
        [SIBLING_IMPORTS_VARIABLE]: cacheDir,
      }),
    ).toEqual([
      `fallback.${ANY}`,
      `fallback/index.${ANY}`,
      `src/fallback.${ANY}`,
      `src/fallback/index.${ANY}`,
    ]);
  });

  it('return no entries when a cached workspace file has no entry for the package', () => {
    const folder = workspaceWith(PACKAGES);
    const cacheDir = mkdtempSync(path.join(root, 'shared-empty-'));
    const environment = { [SIBLING_IMPORTS_VARIABLE]: cacheDir };
    gitAnswers({ status: 0, stdout: '' });

    siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT, environment);
    const [cacheFile = ''] = readdirSync(cacheDir).filter((name) => name.endsWith('.json'));
    writeFileSync(path.join(cacheDir, cacheFile), JSON.stringify({ format: 1, entries: {} }));

    expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT, environment)).toEqual(
      [],
    );
  });
});

it('resolves workspace aliases and excludes missing, outside and data imports', () => {
  const folder = workspaceWith({
    ...PACKAGES,
    'packages/lib/src/price.ts': 'export const price = 1;',
    'packages/lib/data.json': '{}',
    'packages/other/index.ts': 'export {};',
    'tsconfig.json': {
      compilerOptions: {
        baseUrl: '.',
        paths: {
          '#root': ['packages/lib'],
          '#lib/*': ['packages/lib/src/*'],
          '~/*': ['packages/*'],
          '#other': ['packages/other'],
        },
      },
    },
    'apps/web/page.ts': imports(
      '#lib/price',
      '~/lib/src/price',
      '../../packages/lib/src/price',
      '../../packages/lib/missing',
      '../../packages/lib/data.json',
      '../../packages/other/index',
    ),
  });
  expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT)).toEqual(['src/price.ts']);
});

it('has no code entries for unresolved paths and unrelated aliases without a baseUrl', () => {
  const folder = workspaceWith({
    ...PACKAGES,
    'packages/lib/data.json': '{}',
    'packages/other/index.ts': 'export {};',
    'apps/web/tsconfig.json': {
      compilerOptions: {
        paths: {
          '#root': ['../../packages/lib'],
          '#other': ['../../packages/other'],
        },
      },
    },
    'apps/web/page.ts': imports(
      '../../packages/lib/missing',
      '../../packages/lib/data.json',
      '#other',
      '#root/missing',
    ),
  });
  expect(siblingImportEntries(path.join(folder, 'packages/lib'), LAYOUT)).toEqual([]);
});

it('ignores a sibling source removed after the shared import search', () => {
  const folder = workspaceWith({
    ...PACKAGES,
    'packages/lib/src/price.ts': 'export const price = 1;',
    'apps/web/page.ts': imports('../../packages/lib/src/price'),
  });
  const cacheDir = mkdtempSync(path.join(root, 'shared-removed-'));
  const environment = { [SIBLING_IMPORTS_VARIABLE]: cacheDir };
  gitAnswers({ status: 0, stdout: "apps/web/page.ts\0import '../../packages/lib/src/price';" });
  const library = path.join(folder, 'packages/lib');
  expect(siblingImportEntries(library, LAYOUT, environment)).toEqual(['src/price.ts']);
  rmSync(path.join(folder, 'apps/web/page.ts'));
  expect(siblingImportEntries(library, LAYOUT, environment)).toEqual([]);
});
