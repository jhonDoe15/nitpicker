import { describe, expect, it } from 'vitest';
import { lockedPackages, manifestDependencies } from './manifest-lines.mts';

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
