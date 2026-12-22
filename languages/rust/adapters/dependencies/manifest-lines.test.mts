import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';
import {
  lockedPackages,
  manifestDependencies,
  readLockedPackages,
  readManifestDependencies,
} from './manifest-lines.mts';

const temporaryRoot = temporaryRootMaker('rust-manifest-');

const MANIFEST = `[package]
name = "shop"

[dependencies]
serde = "1"
itoa_old = { package = "itoa", version = "0.4" }

[dev-dependencies]
proptest = "1"

[target.'cfg(unix)'.dependencies.libc]
version = "0.2"

[features]
default = []
`;

describe('manifestDependencies', () => {
  it('finds each dependency by its key, in every dependency table, with its crate name', () => {
    expect(Object.fromEntries(manifestDependencies(MANIFEST))).toEqual({
      serde: { line: 5, crate: 'serde' },
      itoa_old: { line: 6, crate: 'itoa' },
      proptest: { line: 9, crate: 'proptest' },
      libc: { line: 11, crate: 'libc' },
    });
  });
});

describe('manifestDependencies forms', () => {
  it('reads dotted and quoted keys, skips comments and stops at array tables', () => {
    const manifest = [
      '[dependencies]',
      'serde.workspace = true',
      '"quoted-crate" = "1" # package = "wrong"',
      'alias.package = "real"',
      '[dependencies."tokio"]',
      '# package = "wrong"',
      'version = "1"',
      '[dev-dependencies]',
      'proptest = "1"',
      '[[bench]]',
      'name = "speed"',
    ].join('\n');

    expect(Object.fromEntries(manifestDependencies(manifest))).toEqual({
      serde: { line: 2, crate: 'serde' },
      'quoted-crate': { line: 3, crate: 'quoted-crate' },
      alias: { line: 4, crate: 'real' },
      tokio: { line: 5, crate: 'tokio' },
      proptest: { line: 9, crate: 'proptest' },
    });
  });
});

describe('lockedPackages', () => {
  it('lists each locked package version with the line of its name', () => {
    const lock = '# generated\nversion = 4\n\n[[package]]\nname = "time"\nversion = "0.1.40"\n';

    expect(lockedPackages(lock)).toEqual(new Map([['time', new Map([['0.1.40', 5]])]]));
  });
});

describe('manifestDependencies repeated and renamed keys', () => {
  it('keeps the first line of a repeated key and adopts the crate of a later rename', () => {
    const manifest = [
      '[dependencies]',
      'serde = "1"',
      'serde = "2"',
      'alias = "1"',
      '[dev-dependencies]',
      'alias = { package = "real" }',
      'serde.version = "3"',
      '[dependencies.tokio]',
      'version = "1"',
      '[build-dependencies]',
      'cc = "1"',
      '[dependencies.sqlx]',
      'package = "sqlx-core"',
      '[dependencies.sqlx]',
      'version = "1"',
    ].join('\n');

    expect(Object.fromEntries(manifestDependencies(manifest))).toEqual({
      serde: { line: 2, crate: 'serde' },
      alias: { line: 4, crate: 'real' },
      tokio: { line: 8, crate: 'tokio' },
      cc: { line: 11, crate: 'cc' },
      sqlx: { line: 12, crate: 'sqlx-core' },
    });
  });
});

describe('manifest and lock files on disk', () => {
  it('reads the files that exist and finds nothing in a missing file or a folder', () => {
    const root = temporaryRoot();
    writeFiles(root, {
      'Cargo.toml': '[dependencies]\nserde = "1"\n',
      'Cargo.lock': '[[package]]\nname = "serde"\nversion = "1.0.0"\n',
    });

    expect(Object.fromEntries(readManifestDependencies(`${root}/Cargo.toml`))).toEqual({
      serde: { line: 2, crate: 'serde' },
    });
    expect(readManifestDependencies(`${root}/missing.toml`)).toEqual(new Map());
    expect(readManifestDependencies(root)).toEqual(new Map());
    expect(readLockedPackages(`${root}/Cargo.lock`)).toEqual(
      new Map([['serde', new Map([['1.0.0', 2]])]]),
    );
    expect(readLockedPackages(undefined)).toEqual(new Map());
    expect(lockedPackages(undefined)).toEqual(new Map());
  });
});
