import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { forOlderCompilers, withoutRejectedOptions, writtenLibs } from './inherited-config.mts';

const writtenProject = temporaryProjectMaker('nitpicker-inherited-config-');

function project(files: Readonly<Record<string, unknown>>): string {
  return writtenProject(
    Object.fromEntries(
      Object.entries(files).map(([file, content]) => [file, JSON.stringify(content)]),
    ),
  );
}

const at = (root: string, file: string) => path.join(root, file).replaceAll('\\', '/');

describe('a config without options TypeScript 5.5 removed', () => {
  it('stays as it is, including when what it extends cannot be read', () => {
    const root = project({ 'base.json': { compilerOptions: { strict: true } } });
    const configPath = path.join(root, 'tsconfig.json');
    const config = { extends: './base.json', compilerOptions: { outDir: 'out' } };
    const broken = { extends: './missing.json', compilerOptions: { out: 'a.js' } };

    expect(withoutRejectedOptions(config, configPath)).toBe(config);
    expect(withoutRejectedOptions(broken, configPath)).toBe(broken);
  });
});

describe('a config whose chain of extended configs cannot be followed', () => {
  it.each([
    ['extends itself through another config', './a.json'],
    ['extends something that is not a name', 1],
  ])('stays as it is when it %s', (_case, extended) => {
    const root = project({
      'a.json': { extends: './b.json' },
      'b.json': { extends: './a.json' },
    });
    const config = { extends: extended, compilerOptions: { out: 'a.js' } };

    expect(withoutRejectedOptions(config, path.join(root, 'tsconfig.json'))).toBe(config);
  });
});

describe('a config that inherits options TypeScript 5.5 removed', () => {
  it('leaves a file list that is not a list as it is written', () => {
    const root = project({
      'base.json': { compilerOptions: { out: 'a.js', typeRoots: 'types' }, include: 'src' },
    });

    expect(
      withoutRejectedOptions({ extends: './base.json' }, path.join(root, 'tsconfig.json')),
    ).toEqual({ compilerOptions: { typeRoots: 'types' }, include: 'src' });
  });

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

    const flat = withoutRejectedOptions(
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

  it('keeps the config directory in any case, as TypeScript reads it', () => {
    const root = project({
      'configs/base.json': {
        compilerOptions: { typeRoots: ['${configdir}/types', '${CONFIGDIR}'], charset: 'utf8' },
        include: ['${ConfigDir}/src'],
      },
    });

    const flat = withoutRejectedOptions(
      { extends: './configs/base.json' },
      path.join(root, 'tsconfig.json'),
    );

    expect(flat).toEqual({
      compilerOptions: { typeRoots: ['${configdir}/types', '${CONFIGDIR}'] },
      include: ['${ConfigDir}/src'],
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

    const flat = withoutRejectedOptions(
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
      withoutRejectedOptions(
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

describe('a config written for a tool on TypeScript 6', () => {
  const textFor = (root: string, config: object) =>
    forOlderCompilers((text) => text)(JSON.stringify(config), path.join(root, 'tsconfig.json'));

  it('leaves out inherited options only TypeScript 7 knows and keeps the others', () => {
    const root = project({
      'configs/base.json': {
        compilerOptions: { checkers: 4, target: 'es2026', outDir: 'out', charset: 'utf8' },
        include: ['lib'],
      },
    });

    const text = textFor(root, {
      extends: './configs/base.json',
      compilerOptions: { singleThreaded: true, strict: true },
    });

    expect(JSON.parse(text)).toEqual({
      compilerOptions: {
        target: 'esnext',
        outDir: at(root, 'configs/out'),
        charset: 'utf8',
        strict: true,
      },
      include: [at(root, 'configs/lib')],
    });
  });

  it('still extends something when it inherits an empty file list, which TypeScript refuses alone', () => {
    const root = project({
      'base.json': { files: [], references: [{ path: './sub' }], compilerOptions: { checkers: 4 } },
    });

    expect(JSON.parse(textFor(root, { extends: './base.json', include: ['src'] }))).toEqual({
      extends: [],
      files: [],
      include: ['src'],
      compilerOptions: {},
    });
  });

  it('keeps the text of a config without them', () => {
    const root = project({ 'base.json': { compilerOptions: { charset: 'utf8' } } });
    const config = { extends: './base.json' };

    expect(textFor(root, config)).toBe(JSON.stringify(config));
  });
});

describe('the libraries a config is written with', () => {
  it('are its own, else the ones of the last config it extends', () => {
    const root = project({
      'a.json': { compilerOptions: { lib: ['es2025'] } },
      'b.json': { compilerOptions: { lib: ['es2026'] } },
    });
    const configPath = path.join(root, 'tsconfig.json');
    const inheriting = { extends: ['./a.json', './b.json'] };

    expect(writtenLibs(inheriting, configPath)).toEqual(['es2026']);
    expect(writtenLibs({ ...inheriting, compilerOptions: { lib: ['dom'] } }, configPath)).toEqual([
      'dom',
    ]);
  });

  it('are its own when a config it extends cannot be read', () => {
    const config = { extends: './missing.json', compilerOptions: { lib: ['es2026'] } };

    expect(writtenLibs(config, path.join(project({}), 'tsconfig.json'))).toEqual(['es2026']);
  });
});
