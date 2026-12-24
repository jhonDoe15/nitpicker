import { describe, expect, it } from 'vitest';
import { changedPackages, closureOf, isLockfile, parseLockfile } from './lockfiles.mts';
import type { Lock } from './lockfiles.mts';

function lockOf(file: string, text: string): Lock {
  const { lock } = parseLockfile(file, text);
  if (lock === undefined) {
    throw new Error(`expected ${file} to parse`);
  }
  return lock;
}

function versionsOf(lock: Lock): Record<string, string[]> {
  return Object.fromEntries([...lock.versions].map(([name, versions]) => [name, [...versions]]));
}

function NPM(lodash: string): string {
  return JSON.stringify({
    lockfileVersion: 3,
    packages: {
      '': { name: 'root' },
      'apps/web': { name: 'web', dependencies: { lodash: '^4' } },
      'node_modules/lodash': { version: lodash },
      'node_modules/react': { version: '19.0.0', dependencies: { scheduler: '^0.25' } },
      'node_modules/scheduler': { version: '0.25.0' },
      'apps/web/node_modules/@acme/ui': { version: '1.0.0' },
    },
  });
}

function PNPM(lodash: string): string {
  return `lockfileVersion: '9.0'
importers:
  apps/web:
    dependencies:
      lodash:
        specifier: ^4
        version: ${lodash}
packages:
  lodash@${lodash}:
    resolution: {integrity: sha512-x}
  react@19.0.0:
    resolution: {integrity: sha512-y}
snapshots:
  lodash@${lodash}: {}
  react-dom@19.0.0(react@19.0.0):
    dependencies:
      react: 19.0.0
`;
}

const YARN_V1 = `# yarn lockfile v1

"lodash@^4.17.20", lodash@^4.17.21:
  version "4.17.21"
  resolved "https://registry.yarnpkg.com/lodash/-/lodash-4.17.21.tgz"

react@^19:
  version "19.0.0"
  dependencies:
    scheduler "^0.25.0"
`;

const YARN_BERRY = `__metadata:
  version: 8

"react@npm:^19":
  version: 19.0.0
  dependencies:
    scheduler: "npm:^0.25.0"
  languageName: node

"web@workspace:apps/web":
  version: 0.0.0-use.local
  dependencies:
    react: "npm:^19"
`;

const UV = `version = 1

[[package]]
name = "api"
version = "0.1.0"
source = { editable = "api" }
dependencies = [{ name = "httpx" }]

[[package]]
name = "httpx"
version = "0.27.0"
dependencies = [{ name = "anyio" }]

[[package]]
name = "anyio"
version = "4.4.0"
`;

describe('lockfiles', () => {
  it('knows the lockfiles it reads', () => {
    expect(
      ['package-lock.json', 'a/pnpm-lock.yaml', 'yarn.lock', 'uv.lock', 'poetry.lock'].map(
        isLockfile,
      ),
    ).toEqual([true, true, true, true, false]);
  });

  it('reads the resolved versions and dependencies of each format', () => {
    expect(versionsOf(lockOf('package-lock.json', NPM('4.17.21')))).toEqual({
      lodash: ['4.17.21'],
      react: ['19.0.0'],
      scheduler: ['0.25.0'],
      '@acme/ui': ['1.0.0'],
    });
    expect(versionsOf(lockOf('pnpm-lock.yaml', PNPM('4.17.21')))).toEqual({
      lodash: ['4.17.21'],
      react: ['19.0.0'],
      'react-dom': ['19.0.0'],
    });
    expect(versionsOf(lockOf('yarn.lock', YARN_V1))['lodash']).toEqual(['4.17.21']);
    expect([...closureOf(lockOf('yarn.lock', YARN_V1), ['react'])]).toEqual(['react', 'scheduler']);
    expect([...closureOf(lockOf('yarn.lock', YARN_BERRY), ['react'])]).toEqual([
      'react',
      'scheduler',
    ]);
    expect([...closureOf(lockOf('uv.lock', UV), ['api'])]).toEqual(['api', 'httpx', 'anyio']);
  });

  it('names the packages whose resolved versions changed', () => {
    const base = lockOf('pnpm-lock.yaml', PNPM('4.17.20'));
    const head = lockOf('pnpm-lock.yaml', PNPM('4.17.21'));

    expect([...changedPackages(base, head)]).toEqual([['lodash', 'lodash 4.17.20 -> 4.17.21']]);
  });

  it('gives no lock for a file it cannot read', () => {
    expect(parseLockfile('package-lock.json', '{').lock).toBeUndefined();
    expect(parseLockfile('package-lock.json', '{"dependencies":{}}').lock).toBeUndefined();
  });

  it('reads the package keys of pnpm lockfile version 5', () => {
    const text = `lockfileVersion: 5.4
packages:
  /lodash/4.17.21:
    resolution: {integrity: sha512-x}
  /@acme/ui/1.0.0:
    dependencies:
      lodash: 4.17.21
`;

    expect(versionsOf(lockOf('pnpm-lock.yaml', text))).toEqual({
      lodash: ['4.17.21'],
      '@acme/ui': ['1.0.0'],
    });
    expect([...closureOf(lockOf('pnpm-lock.yaml', text), ['@acme/ui'])]).toEqual([
      '@acme/ui',
      'lodash',
    ]);
  });

  it('normalises uv package names and follows optional and development dependencies', () => {
    const text = `version = 1

[[package]]
name = "My_Api"
version = "0.1.0"

[package.optional-dependencies]
http = [{ name = "HTTPX" }]

[package.dev-dependencies]
dev = [{ name = "pytest" }]
`;

    expect([...closureOf(lockOf('uv.lock', text), ['my-api'])]).toEqual([
      'my-api',
      'httpx',
      'pytest',
    ]);
  });
});

describe('lockfile entries without a version or a descriptor range', () => {
  it('reads them by name', () => {
    const pnpm = lockOf('pnpm-lock.yaml', 'packages:\n  plain: {}\n  "@acme/x": {}\n');
    const yarn = lockOf('yarn.lock', 'bare:\n  version "1.0.0"\n');
    const uv = lockOf('uv.lock', '[[package]]\nname = "a"\n');

    expect([versionsOf(pnpm), versionsOf(yarn), versionsOf(uv)]).toEqual([
      { plain: [''], '@acme/x': [''] },
      { bare: ['1.0.0'] },
      { a: [''] },
    ]);
  });

  it('gives no lock for a uv lock without packages or a file of another name', () => {
    expect([
      parseLockfile('uv.lock', 'version = 1').lock,
      parseLockfile('poetry.lock', '').lock,
    ]).toEqual([undefined, undefined]);
  });

  it('says which side lacks an added or removed package', () => {
    const none = lockOf('yarn.lock', '');
    const one = lockOf('yarn.lock', 'bare:\n  version "1.0.0"\n');

    expect([changedPackages(none, one), changedPackages(one, none)]).toEqual([
      new Map([['bare', 'bare none -> 1.0.0']]),
      new Map([['bare', 'bare 1.0.0 -> none']]),
    ]);
  });
});
