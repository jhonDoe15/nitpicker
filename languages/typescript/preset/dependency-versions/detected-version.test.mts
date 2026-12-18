import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useProjects } from '../../../../core/init/test-support/projects.mts';
import { detectedMajor, detectedVersion, lowestPeerMajor } from './detected-version.mts';

const project = useProjects();

function manifest(dependencies: Readonly<Record<string, string>>, extra: object = {}): string {
  return JSON.stringify({ name: 'app', dependencies, ...extra });
}

const packageLock = JSON.stringify({
  lockfileVersion: 3,
  packages: {
    '': { dependencies: { react: '>=16.8' } },
    'node_modules/react': { version: '18.3.1' },
  },
});

const pnpmLock = [
  "lockfileVersion: '9.0'",
  '',
  'importers:',
  '',
  '  .:',
  '    dependencies:',
  '      react:',
  '        specifier: ^16 || ^17 || ^18',
  '        version: 18.2.0',
  '      react-dom:',
  '        specifier: ^18.2.0',
  '        version: 18.2.0(react@18.2.0)',
  '',
  'packages:',
  '',
  '  react@18.2.0:',
  '    resolution: {integrity: sha512-x}',
].join('\n');

const pnpmWorkspaceLock = [
  "lockfileVersion: '6.0'",
  'importers:',
  '  .:',
  '    devDependencies:',
  '      typescript:',
  '        specifier: 5.0.0',
  '        version: 5.0.0',
  '  packages/web:',
  '    dependencies:',
  "      'react':",
  '        specifier: ^17.0.0',
  '        version: 17.0.2',
].join('\n');

const yarnClassicLock = [
  '# yarn lockfile v1',
  '',
  '',
  'react@^17.0.0, react@^17.0.2:',
  '  version "17.0.2"',
  '  resolved "https://registry.yarnpkg.com/react/-/react-17.0.2.tgz"',
  '',
  'react@^18.0.0:',
  '  version "18.3.1"',
].join('\n');

const yarnBerryLock = [
  '__metadata:',
  '  version: 8',
  '',
  '"react@npm:>=16.8":',
  '  version: 19.1.0',
  '  resolution: "react@npm:19.1.0"',
].join('\n');

describe('the detected dependency version', () => {
  it('prefers the lockfile over the declared range when nothing is installed', () => {
    const root = project({
      'package.json': manifest({ react: '>=16.8' }),
      'package-lock.json': packageLock,
    });

    expect(detectedVersion(root, 'react')).toEqual({
      name: 'react',
      version: '18.3.1',
      source: 'lockfile',
    });
    expect(detectedMajor(root, 'react')).toBe(18);
  });

  it.each([
    ['a pnpm 9 lockfile', 'pnpm-lock.yaml', pnpmLock, '^16 || ^17 || ^18', '18.2.0'],
    ['a yarn classic lockfile', 'yarn.lock', yarnClassicLock, '^17.0.0', '17.0.2'],
    ['a yarn classic lockfile, other range', 'yarn.lock', yarnClassicLock, '^18.0.0', '18.3.1'],
    ['a yarn berry lockfile', 'yarn.lock', yarnBerryLock, '>=16.8', '19.1.0'],
  ])('reads %s', (_name, lockfile, text, range, version) => {
    const root = project({ 'package.json': manifest({ react: range }), [lockfile]: text });

    expect(detectedVersion(root, 'react')?.version).toBe(version);
  });

  it('reads the importer of a workspace package from the lockfile above it', () => {
    const root = project({
      'package.json': manifest({}, { workspaces: ['packages/*'] }),
      'pnpm-lock.yaml': pnpmWorkspaceLock,
      'packages/web/package.json': manifest({ react: '^17.0.0' }),
    });

    expect(detectedVersion(path.join(root, 'packages/web'), 'react')).toEqual({
      name: 'react',
      version: '17.0.2',
      source: 'lockfile',
    });
  });

  it('falls back to the declared range, read by its first number', () => {
    const root = project({ 'package.json': manifest({ react: '^16 || ^17' }) });

    expect(detectedVersion(root, 'react')).toEqual({
      name: 'react',
      version: '^16 || ^17',
      source: 'declared',
    });
    expect(detectedMajor(root, 'react')).toBe(16);
  });

  it('ignores a lockfile that does not lock the package, and an unreadable lockfile', () => {
    const root = project({
      'package.json': manifest({ react: '^17.0.0' }),
      'package-lock.json': '{ not json',
      'yarn.lock': 'left-pad@^1.0.0:\n  version "1.3.0"\n',
    });

    expect(detectedVersion(root, 'react')?.source).toBe('declared');
  });

  it('prefers the installed package over the lockfile', () => {
    const root = project({
      'package.json': manifest({ react: '^18.0.0' }),
      'package-lock.json': packageLock,
      'node_modules/react/package.json': JSON.stringify({ name: 'react', version: '18.2.0' }),
    });

    expect(detectedVersion(root, 'react')).toEqual({
      name: 'react',
      version: '18.2.0',
      source: 'installed',
    });
  });

  it.each([
    ['an exact version', '19.0.0'],
    ['a caret range', '^19.1.0'],
    ['alternatives', '^16.0.0 || ^17.0.0'],
    ['a lower bound', '>=19'],
  ])('ignores a stale lockfile outside %s', (_name, range) => {
    const root = project({
      'package.json': manifest({ react: range }),
      'package-lock.json': packageLock,
    });

    expect(detectedVersion(root, 'react')?.source).toBe('declared');
  });

  it('reads a single-project pnpm lockfile without importers', () => {
    const lock =
      "lockfileVersion: 5.4\n\ndependencies:\n  react: 17.0.2_peer\n  'react-dom': 17.0.2\n";
    const root = project({
      'package.json': manifest({ 'react-dom': '^17.0.0' }),
      'pnpm-lock.yaml': lock,
    });

    expect(detectedVersion(root, 'react-dom')?.version).toBe('17.0.2');
  });

  it('reads only a lockfile beside a package.json and not past the repository', () => {
    const root = project({
      'package-lock.json': packageLock,
      'outside/app/package.json': manifest({ react: '>=16.8' }),
      'wrap/package.json': manifest({}),
      'wrap/package-lock.json': packageLock,
      'wrap/repo/.git/HEAD': 'ref: refs/heads/main\n',
      'wrap/repo/package.json': manifest({ react: '>=16.8' }),
    });

    expect(detectedVersion(path.join(root, 'outside/app'), 'react')?.source).toBe('declared');
    expect(detectedVersion(path.join(root, 'wrap/repo'), 'react')?.source).toBe('declared');
  });

  it('reports nothing for a package the project does not use', () => {
    const root = project({ 'package.json': manifest({}) });

    expect(detectedVersion(root, 'react')).toBeUndefined();
    expect(detectedMajor(root, 'react')).toBeUndefined();
  });

  it('reads a legacy lockfile that lists dependencies without packages', () => {
    const legacy = JSON.stringify({
      lockfileVersion: 1,
      dependencies: { react: { version: '17.0.2' } },
    });
    const root = project({
      'package.json': manifest({ react: '^17.0.0' }),
      'package-lock.json': legacy,
    });

    expect(detectedVersion(root, 'react')?.version).toBe('17.0.2');
  });

  it('prefers the nested install of a workspace package in the lockfile above it', () => {
    const nestedLock = JSON.stringify({
      lockfileVersion: 3,
      packages: {
        'node_modules/react': { version: '18.3.1' },
        'packages/web/node_modules/react': { version: '17.0.2' },
      },
    });
    const root = project({
      'package.json': manifest({}, { workspaces: ['packages/*'] }),
      'package-lock.json': nestedLock,
      'packages/web/package.json': manifest({ react: '^17.0.0' }),
    });

    expect(detectedVersion(path.join(root, 'packages/web'), 'react')?.version).toBe('17.0.2');
  });

  it('takes the only locked version of a yarn package when no entry matches the range', () => {
    const root = project({
      'package.json': manifest({ react: '^17.0.5' }),
      'yarn.lock': yarnClassicLock.slice(0, yarnClassicLock.indexOf('react@^18')),
    });

    expect(detectedVersion(root, 'react')?.version).toBe('17.0.2');
  });

  it('accepts a locked version for a range without a number', () => {
    const root = project({
      'package.json': manifest({ react: '*' }),
      'package-lock.json': packageLock,
    });

    expect(detectedVersion(root, 'react')).toEqual({
      name: 'react',
      version: '18.3.1',
      source: 'lockfile',
    });
  });

  it('reports nothing for a specifier that resolves outside any package', () => {
    const root = project({ 'package.json': manifest({}) });
    const loose = project({ 'lib/index.js': 'x' });

    expect(detectedVersion(root, path.join(loose, 'lib/index.js'))).toBeUndefined();
  });
});

describe('the lowest peer major', () => {
  it.each([
    ['alternatives', '^18 || ^17', 17],
    ['an upper bound among alternatives', '<17 || ^18', 18],
    ['a single range', '^19', 19],
    ['only an upper bound', '<17', undefined],
  ])('reads %s', (_name, range, major) => {
    const root = project({
      'package.json': JSON.stringify({ name: 'lib', peerDependencies: { react: range } }),
    });

    expect(lowestPeerMajor(root, 'react')).toBe(major);
  });

  it('reads nothing from a private package or an undeclared peer', () => {
    const peers = { react: '^18' };
    const root = project({
      'package.json': JSON.stringify({ name: 'app', private: true, peerDependencies: peers }),
    });

    expect(lowestPeerMajor(root, 'react')).toBeUndefined();
    expect(lowestPeerMajor(root, 'vue')).toBeUndefined();
  });
});
