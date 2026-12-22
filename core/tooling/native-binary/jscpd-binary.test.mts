import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import {
  executableOf,
  installedBinary,
  jscpdBinary,
  jscpdPackages,
  locatedJscpd,
  usableJscpdBinary,
} from './jscpd-binary.mts';

const LOADER = 'jscpd: /lib/x86_64-linux-gnu/libc.so.6: version GLIBC_2.33 not found';
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-jscpd-binary-'));

function stub(name: string, body: string): string {
  const file = path.join(root, name);
  writeFileSync(file, `#!/bin/sh\n${body}\n`);
  chmodSync(file, 0o755);
  return file;
}

const gnu = stub('gnu', `echo '${LOADER}' >&2\nexit 1`);
const musl = stub('musl', 'exit 0');
const files = new Map([
  ['jscpd-linux-x64-gnu', gnu],
  ['jscpd-linux-x64-musl', musl],
]);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

it('names the executable of a platform', () => {
  expect([executableOf('win32'), executableOf('linux')]).toEqual(['jscpd.exe', 'jscpd']);
});

describe('the jscpd packages to try', () => {
  it('lists the glibc build, then the static musl build, on glibc Linux', () => {
    expect(jscpdPackages('linux', 'x64', 'glibc')).toEqual([
      'jscpd-linux-x64-gnu',
      'jscpd-linux-x64-musl',
    ]);
  });

  it('lists the musl build on musl Linux and one build elsewhere', () => {
    expect(jscpdPackages('linux', 'x64', 'other')).toEqual(['jscpd-linux-x64-musl']);
    expect(jscpdPackages('darwin', 'arm64', 'other')).toEqual(['jscpd-darwin-arm64']);
    expect(jscpdPackages('win32', 'x64', 'other')).toEqual(['jscpd-windows-x64-msvc']);
  });
});

describe.skipIf(process.platform === 'win32')('the jscpd binary that starts', () => {
  it('is the static build when the glibc build cannot load, naming the loader error', () => {
    const packages = [...files.keys()];
    expect(usableJscpdBinary(packages, (name) => files.get(name))).toEqual({
      file: musl,
      failures: [{ name: 'jscpd-linux-x64-gnu', reason: LOADER }],
    });
  });

  it('fails with the loader error when no build starts', () => {
    expect(() => usableJscpdBinary(['jscpd-linux-x64-gnu'], (name) => files.get(name))).toThrow(
      `jscpd cannot start (jscpd-linux-x64-gnu: ${LOADER})`,
    );
  });

  it('fails naming the missing builds when none is installed', () => {
    expect(() => usableJscpdBinary(['jscpd-linux-arm64-gnu'], () => undefined)).toThrow(
      'jscpd cannot start (no jscpd-linux-arm64-gnu build is installed)',
    );
  });

  it('finds an installed build that starts', () => {
    expect(path.basename(jscpdBinary())).toBe('jscpd');
  });
});

describe('the jscpd build an installed package gives', () => {
  const holder = mkdtempSync(path.join(root, 'holder-'));
  const library = path.join(holder, 'node_modules', 'jscpd-linux-x64-musl');
  mkdirSync(path.join(library, 'bin'), { recursive: true });
  writeFileSync(path.join(library, 'package.json'), '{}');
  const bare = path.join(holder, 'node_modules', 'jscpd-linux-x64-gnu');
  mkdirSync(bare, { recursive: true });
  writeFileSync(path.join(bare, 'package.json'), '{}');
  const fetched = (build: { readonly name: string }) => `/fetched/${build.name}`;

  it.skipIf(process.platform === 'win32')(
    'is the executable inside the package, when there is one',
    () => {
      writeFileSync(path.join(library, 'bin', 'jscpd'), '');

      expect(installedBinary(holder, 'jscpd-linux-x64-musl')).toBe(
        path.join(library, 'bin', 'jscpd'),
      );
    },
  );

  it('is nothing for a package without the executable or one that is not installed', () => {
    expect(installedBinary(holder, 'jscpd-linux-x64-gnu')).toBeUndefined();
    expect(installedBinary(holder, 'jscpd-linux-arm64-gnu')).toBeUndefined();
  });

  it('is fetched only for a static musl build that is not installed', () => {
    const locate = locatedJscpd({ root: holder, version: '1.0.0' }, fetched);

    expect(locate('jscpd-linux-arm64-musl')).toBe('/fetched/jscpd-linux-arm64-musl');
    expect(locate('jscpd-linux-arm64-gnu')).toBeUndefined();
  });

  it('is a later version where the installed one publishes none', () => {
    const versions = (build: { readonly name: string; readonly version: string }) => build.version;
    const locate = locatedJscpd({ root: holder, version: '1.0.0' }, versions);

    expect([locate('jscpd-linux-arm64-musl'), locate('jscpd-linux-riscv64-musl')]).toEqual([
      '5.1.2',
      '1.0.0',
    ]);
  });
});
