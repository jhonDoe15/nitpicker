import { mkdirSync, realpathSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import {
  selfPackagePaths,
  withInheritedPaths,
  withSelfPackagePaths,
} from './self-package-paths.mts';

const tempProject = useTempProjects('nitpicker-self-package-');
const PINNED = { types: [], lib: ['ES2022'] };

function baseConfig(): Record<string, unknown> {
  return { compilerOptions: { paths: { '#shared/*': ['./shared/*'] } } };
}

function workspace(manifest: Record<string, unknown>, { linked = true } = {}): string {
  const root = realpathSync(
    tempProject({
      'plugins/node/package.json': JSON.stringify(manifest),
      'plugins/node/src/index.ts': '',
      'tsconfig.base.json': JSON.stringify(baseConfig()),
    }),
  );
  const project = path.join(root, 'plugins', 'node');
  mkdirSync(path.join(root, 'node_modules', '@scope'), { recursive: true });
  const link = path.join(root, 'node_modules', '@scope', 'node');
  if (linked) {
    symlinkSync(project, link);
  } else {
    mkdirSync(link);
  }
  return project;
}

function writtenPaths(text: string, project: string): unknown {
  const written = parseJson(withSelfPackagePaths(text, project));
  return fieldOf(fieldOf(written, 'compilerOptions'), 'paths');
}

const EXPORTS = {
  name: '@scope/node',
  exports: {
    '.': './src/index.ts',
    './alpha': { types: './src/alpha.ts', default: './dist/alpha.js' },
    './package.json': './package.json',
  },
};

describe('self package paths', () => {
  it('maps every export of a linked workspace package to its own sources', () => {
    expect(selfPackagePaths(workspace(EXPORTS))).toEqual({
      '@scope/node': ['./src/index.ts'],
      '@scope/node/alpha': ['./src/alpha.ts'],
      '@scope/node/package.json': ['./package.json'],
    });
  });

  it('maps the entry field and subpaths of a package without exports', () => {
    expect(selfPackagePaths(workspace({ name: '@scope/node', types: 'src/index.ts' }))).toEqual({
      '@scope/node': ['./src/index.ts'],
      '@scope/node/*': ['./*'],
    });
  });

  it.each([
    ['typings', { typings: 'src/index.d.ts', main: 'dist/index.js' }, './src/index.d.ts'],
    ['main', { main: 'src/index.ts' }, './src/index.ts'],
  ])('maps the %s field of a package without the fields before it', (_field, fields, target) => {
    expect(selfPackagePaths(workspace({ name: '@scope/node', ...fields }))).toEqual({
      '@scope/node': [target],
      '@scope/node/*': ['./*'],
    });
  });

  it('maps only the subpaths of a package whose entry fields are all empty', () => {
    const manifest = { name: '@scope/node', types: '', typings: '', main: '' };

    expect(selfPackagePaths(workspace(manifest))).toEqual({ '@scope/node/*': ['./*'] });
  });

  it('leaves packages alone that no workspace link points to', () => {
    expect(selfPackagePaths(workspace(EXPORTS, { linked: false }))).toBeUndefined();
    expect(selfPackagePaths(workspace({ exports: './src/index.ts' }))).toBeUndefined();
  });

  it('leaves a package alone whose manifest is not JSON', () => {
    const project = workspace(EXPORTS);
    writeFileSync(path.join(project, 'package.json'), '{ not json');

    expect(selfPackagePaths(project)).toBeUndefined();
  });

  it('writes the mappings alone when the config declares and inherits no paths', () => {
    expect(writtenPaths(JSON.stringify({ compilerOptions: PINNED }), workspace(EXPORTS))).toEqual({
      '@scope/node': ['./src/index.ts'],
      '@scope/node/alpha': ['./src/alpha.ts'],
      '@scope/node/package.json': ['./package.json'],
    });
  });

  it('returns the text unchanged when the config already maps every export', () => {
    const own = {
      '@scope/node': ['./lib/index.ts'],
      '@scope/node/alpha': ['./lib/alpha.ts'],
      '@scope/node/package.json': ['./package.json'],
    };
    const text = JSON.stringify({ compilerOptions: { ...PINNED, paths: own } });

    expect(withSelfPackagePaths(text, workspace(EXPORTS))).toBe(text);
  });

  it('keeps inherited paths, resolved against the config that declares them', () => {
    const project = workspace(EXPORTS);
    const text = JSON.stringify({ extends: '../../tsconfig.base.json', compilerOptions: PINNED });

    expect(writtenPaths(text, project)).toEqual({
      '#shared/*': [path.join(path.dirname(path.dirname(project)), 'shared/*')],
      '@scope/node': ['./src/index.ts'],
      '@scope/node/alpha': ['./src/alpha.ts'],
      '@scope/node/package.json': ['./package.json'],
    });
  });

  it('resolves inherited paths against the base URL when the config sets one', () => {
    const project = workspace(EXPORTS);
    const root = path.dirname(path.dirname(project));
    writeFileSync(
      path.join(root, 'tsconfig.base.json'),
      JSON.stringify({
        compilerOptions: { ...PINNED, baseUrl: 'src', paths: { '@lib/*': ['lib/*'] } },
      }),
    );
    const text = JSON.stringify({ extends: '../../tsconfig.base.json' });

    expect(writtenPaths(text, project)).toEqual({
      '@lib/*': [path.join(root, 'src', 'lib/*')],
      '@scope/node': ['./src/index.ts'],
      '@scope/node/alpha': ['./src/alpha.ts'],
      '@scope/node/package.json': ['./package.json'],
    });
  });

  it('reads a string export, nested conditions and arrays', () => {
    const exports = {
      '.': [{ node: { types: './src/node.ts' } }, './src/index.ts'],
      './util': null,
    };

    expect(selfPackagePaths(workspace({ name: '@scope/node', exports }))).toEqual({
      '@scope/node': ['./src/node.ts'],
    });
    expect(selfPackagePaths(workspace({ name: '@scope/node', exports: 'src/main.ts' }))).toEqual({
      '@scope/node': ['./src/main.ts'],
    });
  });

  it('adds to the config own paths and never replaces a mapping the project wrote', () => {
    const project = workspace(EXPORTS);
    const own = { '@scope/node': ['./lib/index.ts'] };
    const text = JSON.stringify({ compilerOptions: { ...PINNED, paths: own } });

    expect(writtenPaths(text, project)).toEqual({
      '@scope/node': ['./lib/index.ts'],
      '@scope/node/alpha': ['./src/alpha.ts'],
      '@scope/node/package.json': ['./package.json'],
    });
  });

  it('returns the text unchanged when there is nothing to add', () => {
    const text = '{"compilerOptions":{}}';

    expect(withSelfPackagePaths(text, workspace(EXPORTS, { linked: false }))).toBe(text);
  });
});

describe('inherited paths', () => {
  const inheriting = { extends: '../../tsconfig.base.json', compilerOptions: PINNED };

  it('are written with absolute targets below the tsconfig that states them', () => {
    const project = workspace({ name: '@scope/node' }, { linked: false });
    const written = parseJson(withInheritedPaths(JSON.stringify(inheriting), project));

    expect(fieldOf(fieldOf(written, 'compilerOptions'), 'paths')).toEqual({
      '#shared/*': [path.resolve(project, '../../shared/*')],
    });
  });

  it.each([
    [
      'states its own paths',
      { extends: '../../tsconfig.base.json', compilerOptions: { paths: {} } },
    ],
    ['extends nothing', { compilerOptions: PINNED }],
    ['extends a config without paths', { extends: './tsconfig.plain.json' }],
  ])('leave the text of a config that %s as it is', (_case, config) => {
    const project = workspace({ name: '@scope/node' }, { linked: false });
    writeFileSync(
      path.join(project, 'tsconfig.plain.json'),
      JSON.stringify({ compilerOptions: PINNED }),
    );
    const text = JSON.stringify(config);

    expect(withInheritedPaths(text, project)).toBe(text);
  });

  it.each([
    ['a text', './x', true],
    ['a text', './x', false],
    ['a list of numbers', [1], true],
    ['a list of numbers', [1], false],
  ])(
    'leave the text as it is when the targets are %s (%j), linked: %s',
    (_case, targets, linked) => {
      const project = workspace(EXPORTS, { linked });
      const compilerOptions = { ...PINNED, paths: { '#bad': targets, '#good/*': ['./good/*'] } };
      writeFileSync(
        path.join(project, '../../tsconfig.base.json'),
        JSON.stringify({ compilerOptions }),
      );
      const text = JSON.stringify(inheriting);

      expect([withInheritedPaths(text, project), withSelfPackagePaths(text, project)]).toEqual([
        text,
        text,
      ]);
    },
  );
});
