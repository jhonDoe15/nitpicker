import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { jscpdBinary, jscpdPackages, usableJscpdBinary } from './jscpd-binary.mts';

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
