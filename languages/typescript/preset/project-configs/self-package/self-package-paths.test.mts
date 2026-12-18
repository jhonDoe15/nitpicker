import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { selfPackagePaths, withSelfPackagePaths } from './self-package-paths.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function workspace(manifest: Record<string, unknown>, { linked = true } = {}): string {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-self-package-')));
  roots.push(root);
  const project = path.join(root, 'plugins', 'node');
  mkdirSync(path.join(project, 'src'), { recursive: true });
  writeFileSync(path.join(project, 'package.json'), JSON.stringify(manifest));
  writeFileSync(path.join(root, 'tsconfig.base.json'), JSON.stringify(baseConfig()));
  mkdirSync(path.join(root, 'node_modules', '@scope'), { recursive: true });
  const link = path.join(root, 'node_modules', '@scope', 'node');
  if (linked) {
    symlinkSync(project, link);
  } else {
    mkdirSync(link);
  }
  return project;
}

function baseConfig(): Record<string, unknown> {
  return { compilerOptions: { paths: { '#shared/*': ['./shared/*'] } } };
}

function writtenPaths(text: string, project: string): Record<string, string[]> {
  const written = JSON.parse(withSelfPackagePaths(text, project)) as {
    compilerOptions: { paths: Record<string, string[]> };
  };
  return written.compilerOptions.paths;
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

  it('leaves packages alone that no workspace link points to', () => {
    expect(selfPackagePaths(workspace(EXPORTS, { linked: false }))).toBeUndefined();
    expect(selfPackagePaths(workspace({ exports: './src/index.ts' }))).toBeUndefined();
  });

  it('keeps inherited paths, resolved against the config that declares them', () => {
    const project = workspace(EXPORTS);
    const text = JSON.stringify({ extends: '../../tsconfig.base.json', compilerOptions: {} });
    const written = JSON.parse(withSelfPackagePaths(text, project)) as {
      compilerOptions: { paths: Record<string, string[]> };
    };

    expect(written.compilerOptions.paths).toEqual({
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
      JSON.stringify({ compilerOptions: { baseUrl: 'src', paths: { '@lib/*': ['lib/*'] } } }),
    );
    const text = JSON.stringify({ extends: '../../tsconfig.base.json' });

    expect(writtenPaths(text, project)['@lib/*']).toEqual([path.join(root, 'src', 'lib/*')]);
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
    const text = JSON.stringify({ compilerOptions: { paths: own } });
    const written = JSON.parse(withSelfPackagePaths(text, project)) as {
      compilerOptions: { paths: Record<string, string[]> };
    };

    expect(written.compilerOptions.paths['@scope/node']).toEqual(['./lib/index.ts']);
    expect(written.compilerOptions.paths['@scope/node/alpha']).toEqual(['./src/alpha.ts']);
  });

  it('returns the text unchanged when there is nothing to add', () => {
    const text = '{"compilerOptions":{}}';

    expect(withSelfPackagePaths(text, workspace(EXPORTS, { linked: false }))).toBe(text);
  });
});
