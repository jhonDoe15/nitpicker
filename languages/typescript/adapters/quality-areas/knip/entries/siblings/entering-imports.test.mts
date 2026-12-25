import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, onTestFinished } from 'vitest';
import { environmentWithoutGit } from '../../../../../../../shared/test-support/environment/git-free-environment.mts';
import { writeFileTree } from '../../../../test-support/file-tree.mts';
import { siblingImportEntries } from '../sibling-entries.mts';

const LAYOUT = { excludedGlobs: [], sourceRoots: ['src'] };
const WORKSPACE = {
  'package.json': '{"name":"repo","private":true,"workspaces":["packages/*"]}',
  'packages/lib/package.json': '{"name":"@acme/lib"}',
  'packages/lib/src/price.ts': 'export const net = 1;\n',
  'packages/lib/src/tax.ts': 'export const rate = 1;\n',
  'packages/lib2/package.json': '{"name":"@acme/lib2"}',
  'packages/lib2/src/price.ts': 'export const net = 2;\n',
  'packages/app/package.json': '{"name":"@acme/app"}',
};

const template = mkdtempSync(path.join(tmpdir(), 'entering-imports-template-'));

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

function paths(mapping: Readonly<Record<string, readonly string[]>>): string {
  return JSON.stringify({ compilerOptions: { lib: ['ES2022'], types: [], paths: mapping } });
}

function entered(files: Readonly<Record<string, string>>, isRepository: boolean): string[] {
  const root = mkdtempSync(path.join(tmpdir(), 'entering-imports-'));
  onTestFinished(() => {
    rmSync(root, { recursive: true, force: true });
  });
  writeFileTree(root, { ...WORKSPACE, ...files });
  if (isRepository) {
    cpSync(template, root, { recursive: true });
    git(root, ['add', '.']);
  }
  return siblingImportEntries(path.join(root, 'packages/lib'), LAYOUT);
}

describe.each([
  ['git lists the siblings', true],
  ['there is no repository', false],
])('files a sibling enters by a path or an alias when %s', (_name, isRepository) => {
  it.each<[string, Record<string, string>, string[]]>([
    [
      'a path that names the built file',
      { 'packages/app/src/main.ts': "import '../../lib/src/price.js';\n" },
      ['src/price.ts'],
    ],
    [
      'an import that spans several lines, next to one of a similar folder',
      {
        'packages/app/src/main.ts':
          "import {\n  net,\n} from '../../lib/src/price';\nimport '../../lib2/src/price';\n",
      },
      ['src/price.ts'],
    ],
    [
      'an alias in a config that the tsconfig refers to',
      {
        'packages/app/tsconfig.json': '{"files":[],"references":[{"path":"./tsconfig.app.json"}]}',
        'packages/app/tsconfig.app.json': paths({ '#lib/*': ['../lib/src/*'] }),
        'packages/app/src/main.ts': "import '#lib/tax';\n",
      },
      ['src/tax.ts'],
    ],
    [
      'an alias of the whole workspace in the root tsconfig',
      {
        'tsconfig.json': paths({ '~/*': ['./packages/*'] }),
        'packages/app/src/main.ts': "import '~/lib/src/tax';\nimport '~/lib2/src/price';\n",
      },
      ['src/tax.ts'],
    ],
    [
      'a name below the base folder of the tsconfig',
      {
        'packages/app/tsconfig.json': '{"compilerOptions":{"baseUrl":".."}}',
        'packages/app/src/main.ts': "import 'lib/src/tax';\nimport 'lib2/src/price';\n",
      },
      ['src/tax.ts'],
    ],
    [
      'the longest of two aliases that fit',
      {
        'packages/app/tsconfig.json': paths({
          '#/*': ['../lib/src/*'],
          '#/own/*': ['./src/*'],
        }),
        'packages/app/src/price.ts': 'export const net = 3;\n',
        'packages/app/src/main.ts': "import '#/own/price';\nimport '#/tax';\n",
      },
      ['src/tax.ts'],
    ],
    [
      'a file with a glob character in its name',
      {
        'packages/lib/src/[id].ts': 'export const id = 1;\n',
        'packages/app/src/main.ts': "import '../../lib/src/[id]';\n",
      },
      [String.raw`src/\[id\].ts`],
    ],
    [
      'no file for a missing path, a data file and a text that is no import',
      {
        'packages/lib/src/data.json': '{}',
        'packages/app/src/main.ts':
          "import '../../lib/src/gone';\nimport '../../lib/src/data.json';\nconst text = '../../lib/src/tax';\n",
      },
      [],
    ],
  ])('are found through %s', (_form, files, expected) => {
    expect(entered(files, isRepository)).toEqual(expected);
  });
});
