import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, onTestFinished, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../../../../../shared/processes/run-folder/run-folder.mts';
import {
  SIBLING_IMPORTS_VARIABLE,
  siblingImportsEnvironment,
} from '../../../../../../../../shared/processes/sibling-imports/sibling-imports-folder.mts';
import { environmentWithoutGit } from '../../../../../../../../shared/test-support/environment/git-free-environment.mts';
import { writeFileTree } from '../../../../../test-support/file-tree.mts';
import { siblingImportEntries } from '../../sibling-entries.mts';
import { fixedTermsFor, gitFixedSearch, topDirectories } from './fixed-grep.mts';
import { classifyWorkspaceLines } from './line-classifier.mts';
import { readWorkspaceSearch, writeWorkspaceSearch } from './workspace-cache.mts';

const LAYOUT = { excludedGlobs: [], sourceRoots: ['src'] };
const ANY = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const REPO = path.resolve(tmpdir(), 'virtual-repo');
const repoPath = (...segments: readonly string[]): string => path.join(REPO, ...segments);
const template = mkdtempSync(path.join(tmpdir(), 'workspace-search-template-'));

function git(cwd: string, arguments_: string[]): void {
  execFileSync('git', arguments_, {
    cwd,
    env: { ...environmentWithoutGit(), GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' },
    timeout: 10_000,
  });
}

beforeAll(() => {
  git(template, ['init', '-q']);
});

afterAll(() => {
  rmSync(template, { recursive: true, force: true });
});

function workspaceRepo(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'workspace-search-'));
  onTestFinished(() => {
    rmSync(root, { recursive: true, force: true });
  });
  writeFileTree(root, files);
  cpSync(template, root, { recursive: true });
  git(root, ['add', '.']);
  return root;
}

describe('fixed-string terms for workspace sibling search', () => {
  it('collapses shared scopes, drops longer terms covered by shorter ones, and skips blank or multiline terms', () => {
    const targets = [
      { dir: repoPath('packages/lib'), name: '@acme/lib' },
      { dir: repoPath('packages/lib-ui'), name: '@acme/lib-ui' },
      { dir: repoPath('packages/solo-dir'), name: '@other/solo' },
      { dir: repoPath('packages/plain'), name: 'plain' },
      { dir: repoPath('packages/unnamed'), name: '' },
    ];
    const aliases = new Map<string, readonly string[]>([
      [repoPath('packages/lib'), ['#lib/', '', 'bad\nline', 'bad\rline']],
      [repoPath('packages/plain'), ['~plain/']],
    ]);

    expect(fixedTermsFor(targets, aliases)).toEqual([
      '"',
      "'",
      '`',
      '/lib',
      '/plain',
      '@acme/',
      '/unnamed',
      '/solo-dir',
      '@other/solo/',
    ]);
  });

  it('keeps quoted prefixes for unscoped packages and aliases when no empty alias is present', () => {
    const targets = [
      { dir: repoPath('packages/alpha'), name: 'plain' },
      { dir: repoPath('packages/beta-pkg'), name: '@solo/beta' },
      { dir: repoPath('packages/gamma'), name: '@noslash' },
    ];
    const aliases = new Map<string, readonly string[]>([[repoPath('packages/alpha'), ['#a/']]]);

    expect(fixedTermsFor(targets, aliases)).toEqual([
      '"#a/',
      "'#a/",
      '`#a/',
      '/alpha',
      '/gamma',
      '"plain/',
      "'plain/",
      '`plain/',
      '/beta-pkg',
      '"@noslash/',
      "'@noslash/",
      '`@noslash/',
      '@solo/beta/',
    ]);
  });

  it('keeps only outermost directories as git search roots', () => {
    expect(
      topDirectories([
        repoPath('packages/group/lib'),
        repoPath('packages/group'),
        repoPath('apps/web'),
        repoPath('apps/web'),
      ]),
    ).toEqual([repoPath('apps/web'), repoPath('packages/group')]);
  });
});

describe('in-process classification of fixed-string grep lines', () => {
  const lib = { dir: repoPath('packages/lib'), name: '@acme/lib' };
  const otherLib = { dir: repoPath('tools/lib'), name: '@acme/tools-lib' };
  const plain = { dir: repoPath('packages/plain'), name: 'plain' };
  const noSlash = { dir: repoPath('packages/gamma'), name: '@noslash' };
  const slashed = { dir: repoPath('packages/slashed'), name: 'foo/bar' };
  const quoted = { dir: repoPath("packages/it's-lib"), name: '@acme/quoted' };
  const app = { dir: repoPath('apps/web'), name: '@acme/web' };
  const nested = { dir: repoPath('packages/lib/sub'), name: '@acme/sub' };
  const allMembers = [lib, otherLib, plain, noSlash, slashed, quoted, app, nested];

  it('assigns package subpaths, relative paths, and aliases only from sibling packages', () => {
    const aliasesByTarget = new Map<string, readonly string[]>([
      [lib.dir, ['#lib/']],
      [plain.dir, ['']],
    ]);
    const lines = [
      'no-nul-separator',
      `apps/web/readme.md\0'@acme/lib/in-doc'`,
      `apps/web/page.test.ts\0'@acme/lib/in-test'`,
      `apps/web/no-quotes.ts\0const x = @acme/lib/bare;`,
      `apps/web/one-quote.ts\0const x = "unterminated;`,
      `scripts/outside.ts\0import '@acme/lib/outside';`,
      `packages/lib/own.ts\0import '@acme/lib/self'; import '../lib/src/self'; import '#lib/self';`,
      `packages/lib/sub/child.ts\0import '@acme/lib/from-child'; import '../src/from-child';`,
      `apps/web/page.ts\0import '@acme/lib/fetch'; import '@acme/lib/'; import '@acme/lib/has space';`,
      `apps/web/page.ts\0import 'plain/util'; import '/leading/slash'; import '@acme/only';`,
      `apps/web/special.ts\0import '@noslash/item'; import 'foo/bar/item';`,
      `apps/web/rel.ts\0import '../../lib/src/price'; import './plain/entry'; import 'not-rel/lib';`,
      `apps/web/quoted.ts\0import "../../it's-lib/src/price";`,
      `apps/web/alias.ts\0import '#lib/tax'; import '#other/nope'; import ''; import 'other';`,
    ];

    const result = classifyWorkspaceLines(
      {
        workspaceRoot: REPO,
        targets: [lib, otherLib, plain, noSlash, slashed, quoted],
        allMembers,
        aliasesByTarget,
      },
      lines,
    );

    expect(result).toEqual({
      [lib.dir]: {
        subpaths: ['fetch'],
        files: [repoPath('apps/web/rel.ts'), repoPath('apps/web/alias.ts')],
      },
      [otherLib.dir]: {
        subpaths: [],
        files: [repoPath('packages/lib/own.ts'), repoPath('apps/web/rel.ts')],
      },
      [plain.dir]: {
        subpaths: ['util'],
        files: [
          repoPath('packages/lib/own.ts'),
          repoPath('packages/lib/sub/child.ts'),
          repoPath('apps/web/page.ts'),
          repoPath('apps/web/special.ts'),
          repoPath('apps/web/rel.ts'),
          repoPath('apps/web/quoted.ts'),
          repoPath('apps/web/alias.ts'),
        ],
      },
      [noSlash.dir]: {
        subpaths: ['item'],
        files: [],
      },
      [slashed.dir]: {
        subpaths: ['item'],
        files: [],
      },
      [quoted.dir]: {
        subpaths: [],
        files: [repoPath('apps/web/quoted.ts')],
      },
    });
  });

  it.each([
    ['regular expression characters', ['@a.c/(x)*+?[y]{1}^$|\\/']],
    [
      'more terms than one pattern holds',
      Array.from({ length: 900 }, (_, index) => `@scope/package-${String(index)}/`),
    ],
    ['a term that is not plain ASCII', ['@café/']],
  ])('finds the lines that hold %s, taken literally', (_name, terms) => {
    const last = terms.at(-1) ?? '';
    const root = workspaceRepo({
      'apps/web/a.ts': `// ${last}\n`,
      'apps/web/b.ts': '// @abc/x yy\n',
    });

    expect(
      gitFixedSearch({
        workspaceRoot: root,
        searchRoots: [path.join(root, 'apps')],
        terms,
        environment: {},
      }),
    ).toEqual([`apps/web/a.ts\0// ${last}`, '']);
  });

  it.skipIf(process.platform === 'win32')(
    'searches with fixed strings when git cannot run Perl patterns',
    () => {
      const root = workspaceRepo({ 'apps/web/a.ts': "import '/lib';\n" });
      const shim = mkdtempSync(path.join(tmpdir(), 'git-without-pcre-'));
      const realPath = process.env['PATH'] ?? '';
      const script = `#!/bin/sh\ncase " $* " in *" -P "*) exit 128 ;; esac\nPATH='${realPath}' exec git "$@"\n`;
      writeFileSync(path.join(shim, 'git'), script, { mode: 0o755 });
      vi.stubEnv('PATH', `${shim}${path.delimiter}${realPath}`);
      onTestFinished(() => {
        vi.unstubAllEnvs();
        rmSync(shim, { recursive: true, force: true });
      });

      expect(
        gitFixedSearch({
          workspaceRoot: root,
          searchRoots: [path.join(root, 'apps')],
          terms: ['/lib'],
          environment: {},
        }),
      ).toEqual(["apps/web/a.ts\0import '/lib';", '']);
    },
  );

  it('returns empty lines without invoking git when terms or search roots are empty', () => {
    expect(
      gitFixedSearch({ workspaceRoot: REPO, searchRoots: [], terms: ['/lib'], environment: {} }),
    ).toEqual([]);
    expect(
      gitFixedSearch({
        workspaceRoot: REPO,
        searchRoots: [repoPath('apps/web')],
        terms: [],
        environment: {},
      }),
    ).toEqual([]);
  });
});

describe('per-run workspace cache for sibling imports', () => {
  it('writes and reads the shared folder across calls', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'workspace-cache-'));
    onTestFinished(() => {
      rmSync(folder, { recursive: true, force: true });
    });
    const target = {
      folder,
      workspaceRoot: REPO,
      members: [{ dir: repoPath('packages/lib'), name: '@acme/lib' }],
    };
    const search = {
      [repoPath('packages/lib')]: { subpaths: ['fetch'], files: [repoPath('apps/web/a.ts')] },
    };

    expect(readWorkspaceSearch(target)).toBeUndefined();
    writeWorkspaceSearch(target, search);
    expect(readWorkspaceSearch(target)).toEqual(search);
  });

  it.each([
    ['broken JSON', '{ not json'],
    ['unknown format', JSON.stringify({ format: 99, entries: {} })],
    ['array entries', JSON.stringify({ format: 1, entries: [] })],
    [
      'non-string subpaths',
      JSON.stringify({ format: 1, entries: { a: { subpaths: [1], files: [] } } }),
    ],
    [
      'non-string files',
      JSON.stringify({ format: 1, entries: { a: { subpaths: [], files: [1] } } }),
    ],
  ])('ignores a cached file with %s', (_case, content) => {
    const folder = mkdtempSync(path.join(tmpdir(), 'workspace-cache-bad-'));
    onTestFinished(() => {
      rmSync(folder, { recursive: true, force: true });
    });
    const target = {
      folder,
      workspaceRoot: REPO,
      members: [{ dir: repoPath('packages/lib'), name: '@acme/lib' }],
    };
    writeWorkspaceSearch(target, {});
    const [file = ''] = readdirSync(folder).filter((name) => name.endsWith('.json'));
    writeFileSync(path.join(folder, file), content);

    expect(readWorkspaceSearch(target)).toBeUndefined();
  });

  it('reuses one workspace search across sibling packages and survives an unwritable cache folder', () => {
    const repo = workspaceRepo({
      'package.json': '{"name":"repo","private":true,"workspaces":["packages/*","apps/*"]}',
      'packages/lib/package.json': '{"name":"@acme/lib"}',
      'packages/lib/src/price.ts': 'export const net = 1;\n',
      'packages/core/package.json': '{"name":"@acme/core"}',
      'packages/core/src/tax.ts': 'export const rate = 1;\n',
      'apps/web/package.json': '{"name":"@acme/web"}',
      'apps/web/tsconfig.json': JSON.stringify({
        compilerOptions: {
          lib: ['ES2022'],
          types: [],
          paths: { '#core/*': ['../../packages/core/src/*'] },
        },
      }),
      'apps/web/src/main.ts': [
        "import '@acme/lib/util';",
        "import '../../../packages/lib/src/price';",
        "import '#core/tax';",
      ].join('\n'),
    });
    const runFolder = mkdtempSync(path.join(tmpdir(), 'workspace-run-'));
    onTestFinished(() => {
      rmSync(runFolder, { recursive: true, force: true });
    });
    const environment = siblingImportsEnvironment(runFolder);

    const libEntries = siblingImportEntries(path.join(repo, 'packages/lib'), LAYOUT, environment);
    expect(libEntries).toEqual([
      `util.${ANY}`,
      `util/index.${ANY}`,
      `src/util.${ANY}`,
      `src/util/index.${ANY}`,
      'src/price.ts',
    ]);
    const cacheDir = environment[SIBLING_IMPORTS_VARIABLE] ?? '';
    expect(readdirSync(cacheDir).filter((name) => name.endsWith('.json'))).toHaveLength(1);

    const coreEntries = siblingImportEntries(path.join(repo, 'packages/core'), LAYOUT, environment);
    expect(coreEntries).toEqual(['src/tax.ts']);

    writeFileSync(path.join(repo, 'apps/web/src/main.ts'), "import '@acme/lib/after-cache';\n");
    const libCached = siblingImportEntries(path.join(repo, 'packages/lib'), LAYOUT, environment);
    expect(libCached).toEqual([
      `util.${ANY}`,
      `util/index.${ANY}`,
      `src/util.${ANY}`,
      `src/util/index.${ANY}`,
    ]);

    const blockedFolder = path.join(repo, 'package.json', 'cannot-create');
    expect(
      siblingImportEntries(path.join(repo, 'packages/lib'), LAYOUT, {
        [SIBLING_IMPORTS_VARIABLE]: blockedFolder,
      }),
    ).toEqual([
      `after-cache.${ANY}`,
      `after-cache/index.${ANY}`,
      `src/after-cache.${ANY}`,
      `src/after-cache/index.${ANY}`,
    ]);
  });

  it('ignores git grep.fullName and color.grep settings in a nested workspace and falls back when the temp folder is blocked', () => {
    const repo = workspaceRepo({
      'frontend/package.json': '{"name":"fe","private":true,"workspaces":["packages/*","apps/*"]}',
      'frontend/packages/lib/package.json': '{"name":"@acme/lib"}',
      'frontend/packages/lib/src/price.ts': 'export const net = 1;\n',
      'frontend/apps/web/package.json': '{"name":"@acme/web"}',
      'frontend/apps/web/src/main.ts': [
        "import '@acme/lib/util';",
        "import '../../../packages/lib/src/price';",
      ].join('\n'),
    });
    git(repo, ['config', 'grep.fullName', 'true']);
    git(repo, ['config', 'color.grep', 'always']);

    const expected = [
      `util.${ANY}`,
      `util/index.${ANY}`,
      `src/util.${ANY}`,
      `src/util/index.${ANY}`,
      'src/price.ts',
    ];
    expect(siblingImportEntries(path.join(repo, 'frontend/packages/lib'), LAYOUT)).toEqual(
      expected,
    );
    expect(
      siblingImportEntries(path.join(repo, 'frontend/packages/lib'), LAYOUT, {
        [SHARED_BUILD_DIRECTORY_ENVIRONMENT]: path.join(repo, 'frontend/package.json'),
      }),
    ).toEqual(expected);
  });

  it('returns empty entries when git grep finds no matching lines', () => {
    const repo = workspaceRepo({
      'package.json': '{"name":"repo","private":true,"workspaces":["packages/*","apps/*"]}',
      'packages/lib/package.json': '{"name":"@acme/lib"}',
      'apps/web/package.json': '{"name":"@acme/web"}',
      'apps/web/src/main.ts': 'export const none = 1;\n',
    });

    expect(siblingImportEntries(path.join(repo, 'packages/lib'), LAYOUT)).toEqual([]);
  });
});
