import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { compareText } from '../../../../../shared/paths/path-order.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { runDeadCode } from '../runners/repository.mts';
import { nestedPackageFolders, publishedSourceEntries } from './package-entries.mts';
import { environmentWithoutGit } from '../../../../../shared/test-support/environment/git-free-environment.mts';

const packageRoot = path.resolve(import.meta.dirname, '../../../../..');
let directories: string[];

beforeEach(() => {
  directories = [];
});

afterEach(() => {
  for (const directory of directories) rmSync(directory, { recursive: true, force: true });
  vi.unstubAllEnvs();
});

function writeFiles(root: string, files: Readonly<Record<string, unknown>>) {
  writeFileTree(
    root,
    Object.fromEntries(
      Object.entries(files).map(([name, text]) => [
        name,
        typeof text === 'string' ? text : JSON.stringify(text),
      ]),
    ),
  );
}

function project(files: Readonly<Record<string, unknown>>) {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-package-entries-'));
  directories.push(root);
  symlinkSync(path.join(packageRoot, 'node_modules'), path.join(root, 'node_modules'));
  writeFiles(root, files);
  return root;
}

async function unusedFiles(
  root: string,
  layout: { sourceRoots: string[] } = { sourceRoots: ['src'] },
  rules: readonly string[] = ['files'],
): Promise<string[]> {
  const policyFile = path.join(root, '.nitpicker-test-policy.json');
  writeFileSync(
    policyFile,
    JSON.stringify({ exclude: [], layout, exceptions: [], thresholds: {} }),
  );
  vi.stubEnv('NITPICKER_POLICY', policyFile);
  const findings = await runDeadCode({
    projectRoot: root,
    projectPolicyRoot: packageRoot,
    policyRoot: packageRoot,
    toolRoot: packageRoot,
    liveProjectRoot: packageRoot,
    analyzerName: 'dead-code',
    kind: 'dead-code',
    snapshot: 'head',
    legacyInventory: '',
    crapScoreLimit: 0,
    baselineRoot: undefined,
    baselineMovesFile: undefined,
    mutationScope: undefined,
    environment: process.env,
  });
  return findings
    .filter(({ rule }) => rules.includes(rule))
    .map(({ rule, path: file }) => (rules.length === 1 ? file : `${rule} ${file}`))
    .toSorted(compareText);
}

const LIBRARY = {
  'package.json': {
    name: 'lib',
    type: 'module',
    main: './dist/index.js',
    exports: {
      '.': { types: './dist/index.d.ts', default: './dist/index.js' },
      './utils': { default: './dist/utils.js' },
      './vanilla/internals': { default: './dist/vanilla/internals.js' },
    },
  },
  'src/index.ts': "export const index = 'index';\n",
  'src/utils.ts': "export const utils = 'utils';\n",
  'src/vanilla/internals.ts': "export const internals = 'internals';\n",
  'src/dead.ts': "export const dead = 'dead';\n",
};

describe('published package entry points', () => {
  it('maps exports and main paths in the build output back to their sources', () => {
    expect(publishedSourceEntries(project(LIBRARY), ['src'])).toEqual([
      'src/index.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'src/utils.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'src/vanilla/internals.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
    ]);
  });

  it('are not reported as unused files, while a file nothing uses still is', async () => {
    expect(await unusedFiles(project(LIBRARY))).toEqual(['src/dead.ts']);
  });
});

describe('published entries read from the manifest', () => {
  it.each([
    ['no manifest', undefined],
    ['a manifest that is not JSON', '{'],
    ['a manifest that is not an object', '5'],
  ])('are none for %s', (_, manifest) => {
    const root = project(manifest === undefined ? {} : { 'package.json': manifest });

    expect(publishedSourceEntries(root, ['src'])).toEqual([]);
  });

  it.each([
    ['an entry outside the project', { main: '../shared/index.js' }, []],
    ['an entry that is no code file', { bin: './cli' }, []],
    ['an entry that ends in a slash', { module: 'dist/lib.js/' }, []],
    ['an entry that is a source file', { main: 'src/index.ts' }, ['src/index.ts']],
    ['an entry that is a script outside the build output', { main: 'index.js' }, []],
  ])('skip or keep %s', (_, fields, expected) => {
    const root = project({ 'package.json': { name: 'lib', ...fields } });

    expect(publishedSourceEntries(root, ['src'])).toEqual(expected);
  });
});

const NESTED = {
  'package.json': { name: 'repo', type: 'module', private: true, workspaces: ['website'] },
  'pnpm-workspace.yaml': 'packages:\n  - .\n  - website\n',
  'src/main.ts': "export const main = 'main';\n",
  'src/dead.ts': "export const dead = 'dead';\n",
  'website/package.json': {
    name: 'site',
    private: true,
    dependencies: { gatsby: '5.0.0' },
  },
  'website/gatsby-browser.js': 'export const onClientEntry = () => {};\n',
  'website/api/contact.js': 'export default function handler() {}\n',
};

describe('a nested package with its own package.json', () => {
  it('is its own package: its folder is found', () => {
    expect(nestedPackageFolders(project(NESTED), ['src', 'test'])).toEqual(['website']);
  });

  it('leaves its files out of the root dead-code check, and still reports the root ones', async () => {
    expect(await unusedFiles(project(NESTED))).toEqual(['src/dead.ts']);
  });

  it('keeps a package folder inside a source root in the check', () => {
    const root = project({
      ...NESTED,
      'src/inner/package.json': { name: 'inner' },
      'src/inner/orphan.ts': 'export const orphan = 1;\n',
    });

    expect(nestedPackageFolders(root, ['src', 'test'])).toEqual(['website']);
  });
});

describe('a nested package that holds analyzed code', () => {
  const PACKAGE = {
    'package.json': { name: 'repo', private: true, workspaces: ['packages/core'] },
    'packages/core/package.json': { name: 'core', type: 'module', main: './src/main.ts' },
    'packages/core/src/main.ts': "export const main = 'main';\n",
    'packages/core/src/dead.ts': "export const dead = 'dead';\n",
  };

  it('is not left out when a source root is inside it', async () => {
    const root = project(PACKAGE);

    expect(nestedPackageFolders(root, ['packages/core/src'])).toEqual([]);
    expect(await unusedFiles(root, { sourceRoots: ['packages/core/src'] })).toEqual([
      'packages/core/src/dead.ts',
    ]);
  });

  it('is not left out when the source root is the project root', () => {
    expect(nestedPackageFolders(project(PACKAGE), ['.'])).toEqual([]);
  });
});

describe('published entries built with an outDir and rootDir', () => {
  it('map by the tsconfig before the naming heuristic', () => {
    const root = project({
      'package.json': { name: 'lib', main: './out/a.js', exports: { './b': './out/deep/b.js' } },
      'tsconfig.json': { compilerOptions: { rootDir: 'lib-src', outDir: 'out' } },
    });

    expect(publishedSourceEntries(root, ['src'])).toEqual([
      'lib-src/a.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
      'lib-src/deep/b.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
    ]);
  });
});

describe('published entries built where the tsconfig cannot say the source', () => {
  const ANY = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';

  it.each([
    [
      'a rootDir outside the project',
      { rootDir: '../src', outDir: 'out' },
      'out/a.js',
      `src/a.${ANY}`,
    ],
    [
      'an outDir at the project root',
      { rootDir: 'lib-src', outDir: '.' },
      'lib/a.js',
      `src/a.${ANY}`,
    ],
    [
      'an outDir outside the project',
      { rootDir: 'lib-src', outDir: '../out' },
      'lib/a.js',
      `src/a.${ANY}`,
    ],
    ['no rootDir', { outDir: 'out' }, 'out/a.js', `src/a.${ANY}`],
  ])('fall back to the naming heuristic for %s', (_, compilerOptions, main, expected) => {
    const root = project({
      'package.json': { name: 'lib', main },
      'tsconfig.json': { compilerOptions },
    });

    expect(publishedSourceEntries(root, ['src'])).toEqual([expected]);
  });

  it('map by the tsconfig to the project root when the rootDir is the root', () => {
    const root = project({
      'package.json': { name: 'lib', main: 'dist/a.js' },
      'tsconfig.json': { compilerOptions: { rootDir: '.', outDir: 'dist' } },
    });

    expect(publishedSourceEntries(root, ['src'])).toEqual([`a.${ANY}`]);
  });
});

describe('tests, stories, mocks and fixtures', () => {
  it('are entries or skipped, so only code nothing reaches is reported', async () => {
    const root = project({
      'package.json': { name: 'app', type: 'module', private: true },
      'src/main.ts': "export const main = 'main';\n",
      'src/format.ts': 'export const format = (value: number) => String(value);\n',
      'src/format.test.ts': "import { format } from './format';\nformat(1);\n",
      'src/Button.tsx': 'export const Button = () => null;\n',
      'src/Button.stories.tsx': "import { Button } from './Button';\nexport default { Button };\n",
      'src/__mocks__/api.ts': "import { format } from '../format';\nexport const api = format;\n",
      'src/__fixtures__/data.ts': "export const data = 'data';\n",
      'src/old.ts': "export const old = 'old';\n",
    });

    expect(await unusedFiles(root)).toEqual(['src/old.ts']);
  });
});

describe('application entries', () => {
  it('come from a bundler config and the conventional entry names', async () => {
    const root = project({
      'package.json': { name: 'web', type: 'module', private: true },
      'webpack.config.js': [
        "const path = require('path');",
        'module.exports = {',
        "  entry: { app: ['./src/root.tsx'], admin: path.resolve(__dirname, 'src/admin') },",
        "  plugins: [new HtmlPlugin({ template: './src/index.html' })],",
        '};',
        '',
      ].join('\n'),
      'src/root.tsx': "import { Panel } from './Panel';\nexport default Panel;\n",
      'src/Panel.tsx': 'export const Panel = () => null;\n',
      'src/admin/index.ts': "export const admin = 'admin';\n",
      'src/Orphan.tsx': 'export const Orphan = () => null;\n',
      'src/Orphan.test.tsx': "import { Orphan } from './Orphan';\nOrphan();\n",
      'src/unused.ts': "export const unused = 'unused';\n",
    });

    expect(
      await unusedFiles(root, { sourceRoots: ['src'] }, ['files', 'test-only-export']),
    ).toEqual(['files src/unused.ts', 'test-only-export src/Orphan.tsx']);
  });

  it('take a conventional src/index file when no bundler config names it', async () => {
    const root = project({
      'package.json': { name: 'web', type: 'module', private: true },
      'src/index.tsx': "import { App } from './App';\nexport default App;\n",
      'src/App.tsx': 'export const App = () => null;\n',
      'src/unused.ts': "export const unused = 'unused';\n",
    });

    expect(await unusedFiles(root)).toEqual(['src/unused.ts']);
  });
});

const SUBPATH_WORKSPACE = {
  'package.json': { name: 'repo', private: true, workspaces: ['packages/*', 'apps/*'] },
  'packages/lib/package.json': { name: '@acme/lib', type: 'module', private: true },
  'packages/lib/fetchUsername.ts':
    "import { clean } from './text/clean';\nexport const fetchUsername = clean;\n",
  'packages/lib/text/clean.ts': 'export const clean = (value: string) => value.trim();\n',
  'packages/lib/hooks/index.ts': 'export const useLib = () => null;\n',
  'packages/lib/testOnly.ts': "export const testOnly = 'test';\n",
  'packages/lib/unused.ts': "export const unused = 'unused';\n",
  'apps/web/package.json': { name: '@acme/web', private: true },
  'apps/web/page.ts': [
    "import { fetchUsername } from '@acme/lib/fetchUsername';",
    "import { useLib } from '@acme/lib/hooks';",
    'export const page = [fetchUsername, useLib];',
    '',
  ].join('\n'),
  'apps/web/page.test.ts': "import { testOnly } from '@acme/lib/testOnly';\ntestOnly;\n",
};

describe('a workspace package that siblings import by subpath', () => {
  const HERMETIC = {
    ...environmentWithoutGit(),
    GIT_CONFIG_GLOBAL: '/dev/null',
    GIT_CONFIG_NOSYSTEM: '1',
  };
  const GIT_TIMEOUT_MS = 30_000;
  const EXPECTED_UNUSED = ['testOnly.ts', 'unused.ts'];
  const tracked = mkdtempSync(path.join(tmpdir(), 'nitpicker-package-entries-tracked-'));

  beforeAll(() => {
    symlinkSync(path.join(packageRoot, 'node_modules'), path.join(tracked, 'node_modules'));
    writeFiles(tracked, SUBPATH_WORKSPACE);
    spawnSync('git', ['init', '-q'], { cwd: tracked, env: HERMETIC, timeout: GIT_TIMEOUT_MS });
    spawnSync('git', ['add', '-A', 'packages', 'apps'], {
      cwd: tracked,
      env: HERMETIC,
      timeout: GIT_TIMEOUT_MS,
    });
  });

  afterAll(() => {
    rmSync(tracked, { recursive: true, force: true });
  });

  it('counts the files they import as used without git', async () => {
    const root = project(SUBPATH_WORKSPACE);

    expect(await unusedFiles(path.join(root, 'packages/lib'), { sourceRoots: ['.'] })).toEqual(
      EXPECTED_UNUSED,
    );
  });

  it('counts the files they import as used in a git repository', async () => {
    expect(await unusedFiles(path.join(tracked, 'packages/lib'), { sourceRoots: ['.'] })).toEqual(
      EXPECTED_UNUSED,
    );
  });
});

describe('exports that point at TypeScript sources', () => {
  const CORE = {
    'package.json': {
      name: '@acme/core',
      type: 'module',
      private: true,
      exports: {
        './ast': { '@acme/source': './src/ast/index.ts', default: './dist/ast/index.js' },
        './ast/*': { '@acme/source': './src/ast/*.ts' },
      },
    },
    'src/ast/index.ts': "export { isNode } from './is.generated';\n",
    'src/ast/is.generated.ts': 'export const isNode = (value: unknown) => value !== null;\n',
    'src/ast/factory.ts': 'export const create = () => ({});\n',
    'src/helper.ts': 'export const helper = () => 1;\n',
    'src/helper.test.ts':
      "import { helper } from './helper';\nimport { isNode } from './ast';\nhelper();\nisNode(1);\n",
  };

  it('are entries, also in a private package', () => {
    expect(publishedSourceEntries(project(CORE), ['src'])).toEqual([
      'src/ast/*.ts',
      'src/ast/index.ts',
      'src/ast/index.{ts,tsx,mts,cts,js,jsx,mjs,cjs}',
    ]);
  });

  it('keep their exports out of the test-only report, and still report a helper only tests use', async () => {
    expect(
      await unusedFiles(project(CORE), { sourceRoots: ['src'] }, ['files', 'test-only-export']),
    ).toEqual(['test-only-export src/helper.ts']);
  });
});

describe('a package tool config whose plugins the workspace root lists', () => {
  it('does not report plugins the root package.json lists, and still reports source imports', async () => {
    const root = project({
      'package.json': {
        name: 'repo',
        private: true,
        workspaces: ['packages/*'],
        devDependencies: { 'eslint-plugin-react': '7.0.0' },
      },
      'packages/ui/package.json': {
        name: '@acme/ui',
        type: 'module',
        private: true,
        devDependencies: { vitest: '3.0.0' },
      },
      'packages/ui/vitest.config.ts':
        "import react from 'eslint-plugin-react';\nexport default { plugins: [react] };\n",
      'packages/ui/src/main.ts':
        "import chunk from 'lodash/chunk';\nimport { config } from './config.js';\nexport const main = [chunk, config];\n",
      'packages/ui/src/config.ts':
        "import react from 'eslint-plugin-react';\nexport const config = react;\n",
    });

    expect(
      await unusedFiles(path.join(root, 'packages/ui'), { sourceRoots: ['src'] }, [
        'unlisted-dependency',
      ]),
    ).toEqual(['src/config.ts', 'src/main.ts']);
  });
});
