import { describe, expect, it } from 'vitest';
import { fieldsOf } from '../../../../../shared/values/readers.mts';
import { resolveLayout } from '../../layout.mts';
import { tsconfigTransform } from '../../layout/test-support/layout-views.mts';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import {
  ancestorAmbientFiles,
  withAncestorSourceOptions,
  withRootFiles,
} from './ancestor-options.mts';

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
    [
      'an edition only TypeScript 7 knows',
      { lib: ['ES2026.Math', 'dom'] },
      { ...own, lib: ['es2026.math', 'dom'] },
    ],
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

describe('the ambient files a project takes from an ancestor tsconfig', () => {
  it('takes global scripts, global and module blocks and UMD globals, not plain modules', () => {
    const root = projectWith({
      ...repository,
      'tsconfig.json': JSON.stringify({ include: ['app', 'shared', 'types'] }),
      'app/src/main.ts': 'export const main = 1;\n',
      'types/assets.d.ts': 'declare const VERSION: string;\n',
      'types/config.d.ts':
        "import type { Shape } from './shape';\nexport interface Config { shape: Shape }\n",
      'types/shape.d.ts': 'export interface Shape {\n  declare: boolean;\n}\n',
      'types/umd.d.ts':
        'export = Widget;\nexport as namespace Widget;\ndeclare const Widget: number;\n',
      'types/commented.d.ts':
        '/*\nexport nothing\n*/\ndeclare namespace Env {\nexport const mode: string;\n}\n',
      'types/indented.d.ts': 'export {};\n  declare global {\n    var flag: boolean;\n  }\n',
      'shared/setup.ts': 'declare global {\n  var mock: number;\n}\nexport {};\n',
      'shared/http.ts':
        "import 'node:http';\ndeclare module 'node:http' {\n  interface Agent { id: string }\n}\n",
      'shared/helper.ts': 'export const helper = 1;\n',
    });

    expect(ancestorAmbientFiles(`${root}/app`)).toEqual([
      '../shared/http.ts',
      '../shared/setup.ts',
      '../types/assets.d.ts',
      '../types/commented.d.ts',
      '../types/indented.d.ts',
      '../types/umd.d.ts',
    ]);
  });

  it.each([
    [true, ['../types/assets.d.ts']],
    [false, undefined],
  ])('are listed in its own config when it asks for root files: %s', (projectRootFiles, files) => {
    const root = projectWith({
      ...repository,
      'tsconfig.json': JSON.stringify({ include: ['app', 'types'] }),
      'app/src/main.ts': 'export const main = 1;\n',
      'types/assets.d.ts': 'declare const VERSION: string;\n',
    });
    const transform = tsconfigTransform('tsconfig.quality.json', resolveLayout(), {
      projectRootFiles,
    });

    const config = fieldsOf(
      JSON.parse(transform('{"include":[],"exclude":[]}', `${root}/app/config.json`)),
    );

    expect([config['extends'], config['files']]).toEqual(['../tsconfig.json', files]);
  });
});
