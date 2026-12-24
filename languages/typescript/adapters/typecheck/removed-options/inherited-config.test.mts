import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { withoutRemovedOptions } from './inherited-config.mts';

const roots: string[] = [];

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

function project(files: Readonly<Record<string, unknown>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-inherited-config-'));
  roots.push(root);
  for (const [file, content] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), JSON.stringify(content));
  }
  return root;
}

const at = (root: string, file: string) => path.join(root, file).replaceAll('\\', '/');

describe('a config without options TypeScript 5.5 removed', () => {
  it('stays as it is, including when what it extends cannot be read', () => {
    const root = project({ 'base.json': { compilerOptions: { strict: true } } });
    const configPath = path.join(root, 'tsconfig.json');
    const config = { extends: './base.json', compilerOptions: { outDir: 'out' } };
    const broken = { extends: './missing.json', compilerOptions: { out: 'a.js' } };

    expect(withoutRemovedOptions(config, configPath)).toBe(config);
    expect(withoutRemovedOptions(broken, configPath)).toBe(broken);
  });
});

describe('a config that inherits options TypeScript 5.5 removed', () => {
  it('flattens a package and a list, keeping paths where their config put them', () => {
    const root = project({
      'node_modules/@scope/base/package.json': { name: '@scope/base' },
      'node_modules/@scope/base/tsconfig.json': {
        compilerOptions: { typeRoots: ['types'], outDir: '${configDir}/out', strict: true },
        include: ['lib'],
      },
      'configs/aliases.json': {
        compilerOptions: { paths: { '@a/*': ['a/*'] }, keyofStringsOnly: true },
      },
    });

    const flat = withoutRemovedOptions(
      {
        extends: ['@scope/base', './configs/aliases'],
        compilerOptions: { strict: false, charset: 'utf8' },
        include: ['src'],
        references: [{ path: './other' }],
      },
      path.join(root, 'tsconfig.json'),
    );

    expect(flat).toEqual({
      compilerOptions: {
        typeRoots: [at(root, 'node_modules/@scope/base/types')],
        outDir: '${configDir}/out',
        strict: false,
        paths: { '@a/*': [at(root, 'configs/a/*')] },
      },
      include: ['src'],
      references: [{ path: './other' }],
    });
  });

  it('takes file lists from the extended config and leaves paths next to a baseUrl', () => {
    const root = project({
      'configs/base.json': {
        compilerOptions: { baseUrl: '.', paths: { '@a/*': ['a/*'] }, out: 'a.js' },
        include: ['../src'],
        references: [{ path: '../inherited' }],
      },
    });

    const flat = withoutRemovedOptions(
      { extends: './configs/base.json' },
      path.join(root, 'tsconfig.json'),
    );

    expect(flat).toEqual({
      compilerOptions: { baseUrl: at(root, 'configs'), paths: { '@a/*': ['a/*'] } },
      include: [at(root, 'src')],
    });
  });

  it('resolves paths against a baseUrl that another config of the chain sets', () => {
    const root = project({
      'configs/paths.json': {
        compilerOptions: { paths: { '@a/*': ['a/*'] }, preserveValueImports: true },
      },
    });
    const configPath = path.join(root, 'tsconfig.json');
    const withPaths = (baseUrl: string | null) =>
      withoutRemovedOptions(
        { extends: './configs/paths.json', compilerOptions: { baseUrl } },
        configPath,
      );

    expect(withPaths('.')).toEqual({
      compilerOptions: { baseUrl: '.', paths: { '@a/*': ['a/*'] } },
    });
    expect(withPaths(null)).toEqual({
      compilerOptions: { baseUrl: null, paths: { '@a/*': [at(root, 'configs/a/*')] } },
    });
  });
});
