import { mkdirSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  nestedCheckout,
  useGitCheckouts,
} from '../../../../core/diff/git/test-support/git-checkout.mts';
import { resolveLayoutFor } from '../layout.mts';
import { codeFilesUnder, takeProjectProgram, walkRules } from './program.mts';
import { loadPackages } from './workspace/packages.mts';
import { createProject, removeProject } from './test-support/project.mts';

const { gitCheckout } = useGitCheckouts();
let root: string;

function projectWith(files: Readonly<Record<string, unknown>>) {
  root = createProject(files);
  symlinkSync(path.join(root, 'src/real'), path.join(root, 'src/linked'));
  symlinkSync(path.join(root, 'src/real/a.ts'), path.join(root, 'src/alias.ts'));
  mkdirSync(path.join(root, 'src/real/deep'));
  writeFileSync(path.join(root, 'src/real/deep/b.ts'), '');
  return walkRules({ projectRoot: root, layout: resolveLayoutFor({ layout: {} }) });
}

afterEach(() => {
  removeProject(root);
});

describe('the files and directories that the walk of a project reaches', () => {
  const files = {
    'src/real/a.ts': '',
    'src/types.d.ts': '',
    'src/notes.md': '',
    'src/.cache/c.ts': '',
    'dist/d.ts': '',
    'src/generated/g.ts': '',
    'generated/g.ts': '',
  };

  it('accepts a code file in a plain directory', () => {
    const rules = projectWith(files);

    expect(rules.isFile(path.join(root, 'src/real/a.ts'))).toBe(true);
    expect(rules.isFile(path.join(root, 'src/real/deep/b.ts'))).toBe(true);
    expect(rules.isDirectory(path.join(root, 'src/real'))).toBe(true);
    expect(rules.isDirectory(root)).toBe(true);
  });

  it('leaves out declaration files, other files, and files that are links', () => {
    const rules = projectWith(files);
    const reached = ['src/types.d.ts', 'src/notes.md', 'src/alias.ts', 'src/missing.ts'].map(
      (file) => rules.isFile(path.join(root, file)),
    );

    expect(reached).toEqual([false, false, false, false]);
  });

  it('leaves out what sits in a dot, built, generated, linked or excluded directory', () => {
    const rules = projectWith(files);
    const directories = ['src/.cache', 'dist', 'generated', 'src/linked', 'node_modules'];

    expect(directories.map((dir) => rules.isDirectory(path.join(root, dir)))).toEqual([
      false,
      false,
      false,
      false,
      false,
    ]);
    expect(rules.isFile(path.join(root, 'src/.cache/c.ts'))).toBe(false);
    expect(rules.isFile(path.join(root, 'src/linked/a.ts'))).toBe(false);
    expect(rules.isFile(path.join(root, 'src/linked/deep/b.ts'))).toBe(false);
  });

  it('walks a folder named like build output below the project root', () => {
    const rules = projectWith(files);

    expect(rules.isDirectory(path.join(root, 'src/generated'))).toBe(true);
    expect(rules.isFile(path.join(root, 'src/generated/g.ts'))).toBe(true);
  });

  it('leaves out what lies outside the project', () => {
    const rules = projectWith(files);

    expect(rules.isDirectory(path.dirname(root))).toBe(false);
    expect(rules.isFile(path.join(root, '../elsewhere.ts'))).toBe(false);
  });
});

describe('the consumer files of a sibling package', () => {
  it('include ignored generated code, but not nested checkouts or installed code', () => {
    const checkout = gitCheckout(
      {
        'packages/lib/src/index.ts': '',
        'packages/lib/src/graphql/gql.ts': '',
        'packages/lib/node_modules/dep/index.ts': '',
        ...nestedCheckout('packages/lib/agent', { 'x.ts': '' }),
      },
      ['packages/lib/src/graphql/', 'packages/lib/node_modules/'],
    );
    const layout = resolveLayoutFor({ layout: {} });

    const files = codeFilesUnder([path.join(checkout, 'packages/lib')], layout, checkout);

    expect(files.map((file) => path.relative(checkout, file)).toSorted()).toEqual([
      'packages/lib/src/graphql/gql.ts',
      'packages/lib/src/index.ts',
    ]);
  });
});

describe('the compiler program of a project', () => {
  it('is built for a taker that kept none, and refuses a config that cannot be read', () => {
    root = createProject({
      'src/a.ts': 'export const a = 1;\n',
      'tsconfig.json': '{}',
      'broken.json': '{',
    });
    const layout = resolveLayoutFor({ layout: {} });
    const request = (config: string) => ({
      projectRoot: root,
      configPath: path.join(root, config),
      packagesInfo: loadPackages(root, layout),
      layout,
    });

    const files = takeProjectProgram(request('tsconfig.json')).getRootFileNames();

    expect(files.map((file) => path.relative(root, file))).toEqual(['src/a.ts']);
    expect(() => takeProjectProgram(request('missing.json'))).toThrow(/ENOENT/u);
    expect(() => takeProjectProgram(request('broken.json'))).toThrow(
      /^The TypeScript config could not be read: /u,
    );
  });

  it('is built with an option only TypeScript 7 knows', () => {
    root = createProject({
      'src/a.ts': 'export const a = 1;\n',
      'tsconfig.json': '{ "compilerOptions": { "checkers": 4 } }',
    });
    const layout = resolveLayoutFor({ layout: {} });
    const program = takeProjectProgram({
      projectRoot: root,
      configPath: path.join(root, 'tsconfig.json'),
      packagesInfo: loadPackages(root, layout),
      layout,
    });

    expect(program.getRootFileNames()).toHaveLength(1);
  });
});

describe('the excluded globs of the walk', () => {
  it('compiles a glob only for a directory that has its plain text', () => {
    root = createProject({ 'src/a.ts': '', 'vendor/b.ts': '' });
    const layout = { excludedGlobs: ['**/vendor/**'] };
    const rules = walkRules({ projectRoot: root, layout });
    const compiled = vi.spyOn(path.posix, 'matchesGlob');

    const reached = ['src', 'vendor'].map((folder) => rules.isDirectory(path.join(root, folder)));

    expect(reached).toEqual([true, false]);
    expect(compiled.mock.calls).toEqual([['vendor/x', '**/vendor/**']]);
    compiled.mockRestore();
  });
});
