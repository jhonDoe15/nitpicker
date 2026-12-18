import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { withAncestorSourceOptions, withRootFiles } from './ancestor-options.mts';

const { projectWith } = useTemporaryProjects('nitpicker-ancestor-options-', {
  resolveSymlinks: true,
});

const repository = { '.git/HEAD': 'ref: refs/heads/main\n' };
const own = { strict: true, types: [], lib: ['ES2022'] };
const project = JSON.stringify({ compilerOptions: own });

function ancestorOptions(compilerOptions: Record<string, unknown>): string {
  const root = projectWith({
    ...repository,
    'tsconfig.json': JSON.stringify({ compilerOptions }),
    'app/tsconfig.json': project,
  });
  return withAncestorSourceOptions(project, `${root}/app`);
}

function compilerOptionsOf(text: string): unknown {
  return Reflect.get(JSON.parse(text), 'compilerOptions');
}

describe('the options a project takes from an ancestor tsconfig', () => {
  it('takes the jsx mode, the jsx import source and the libs', () => {
    const merged = ancestorOptions({
      jsx: 'react-jsx',
      jsxImportSource: 'preact',
      lib: ['es2022', 'dom'],
    });

    expect(compilerOptionsOf(merged)).toEqual({
      ...own,
      jsx: 'react-jsx',
      jsxImportSource: 'preact',
      lib: ['es2022', 'dom'],
    });
  });

  it.each([
    ['no jsx mode', { lib: ['es2022'] }, { ...own, lib: ['es2022'] }],
    [
      'a preserved jsx mode',
      { jsx: 'preserve', jsxImportSource: 'preact' },
      { ...own, jsx: 'preserve', jsxImportSource: 'preact' },
    ],
    ['only a jsx mode', { jsx: 'react' }, { ...own, jsx: 'react' }],
  ])('takes only what is set: %s', (_name, ancestor, expected) => {
    expect(compilerOptionsOf(ancestorOptions(ancestor))).toEqual(expected);
  });

  it('keeps the text when the ancestor sets none of them', () => {
    expect(ancestorOptions({ strict: false })).toBe(project);
  });

  it('keeps the text when there is no ancestor tsconfig', () => {
    const root = projectWith({ ...repository, 'app/tsconfig.json': project });

    expect(withAncestorSourceOptions(project, `${root}/app`)).toBe(project);
  });
});

describe('the root files a project lists', () => {
  it.each([
    ['none given', '{"files":["a.ts"]}', [], '{"files":["a.ts"]}'],
    ['a list already there', '{"files":["a.ts"]}', ['b.d.ts'], { files: ['a.ts', 'b.d.ts'] }],
    ['no list yet', '{"include":["src"]}', ['b.d.ts'], { include: ['src'], files: ['b.d.ts'] }],
    ['a list that is not a list', '{"files":"a.ts"}', ['b.d.ts'], { files: ['b.d.ts'] }],
  ])('adds the files to %s', (_name, text, files, expected) => {
    const result = withRootFiles(text, files);

    expect(typeof expected === 'string' ? result : JSON.parse(result)).toEqual(expected);
  });
});
