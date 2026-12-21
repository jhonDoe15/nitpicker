import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { compilerOf, nativeCompilerPath } from '../compiler-binary.mts';
import { resolveTsrs, tsrsPackages } from './tsrs-build.mts';

const LOADER = 'tsrs: /lib/x86_64-linux-gnu/libc.so.6: version GLIBC_2.34 not found';
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-tsrs-build-'));

function stub(name: string, body: string): string {
  const file = path.join(root, name);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, `#!/bin/sh\n${body}\n`);
  chmodSync(file, 0o755);
  return file;
}

const broken = stub('gnu/tsrs', `echo '${LOADER}' >&2\nexit 1`);
const working = stub('musl/tsrs', 'exit 0');
const files = new Map([
  ['@tsrs/linux-x64-gnu', broken],
  ['@tsrs/linux-x64-musl', working],
]);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('the tsrs packages to try', () => {
  it('lists the glibc build, then the static musl build, on glibc Linux', () => {
    expect(tsrsPackages('linux', 'x64', 'glibc')).toEqual([
      '@tsrs/linux-x64-gnu',
      '@tsrs/linux-x64-musl',
    ]);
  });

  it('lists only the musl build on musl Linux, and one build elsewhere', () => {
    expect(tsrsPackages('linux', 'arm64', 'other')).toEqual(['@tsrs/linux-arm64-musl']);
    expect(tsrsPackages('darwin', 'arm64', 'other')).toEqual(['@tsrs/darwin-arm64']);
  });
});

describe.skipIf(process.platform === 'win32')('the tsrs build that starts', () => {
  let warnings: string[];

  beforeEach(() => {
    warnings = [];
    vi.spyOn(process, 'emitWarning').mockImplementation((warning) => {
      warnings.push(String(warning));
    });
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('is the static build when the glibc build cannot load, with one line naming the error', () => {
    const resolution = resolveTsrs([...files.keys()], (name) => files.get(name));
    expect(resolution.file).toBe(working);
    expect(warnings).toEqual([
      `tsrs (@tsrs/linux-x64-gnu) cannot start (${LOADER}); using @tsrs/linux-x64-musl instead.`,
    ]);
  });

  it('is nothing when no build starts, and names the first failure', () => {
    const resolution = resolveTsrs(['@tsrs/linux-x64-gnu'], (name) => files.get(name));
    expect(resolution).toEqual({
      file: undefined,
      failure: { tool: 'tsrs (@tsrs/linux-x64-gnu)', reason: LOADER },
    });
  });

  it('makes the compiler tsgo, with one line, when the named tsrs binary cannot start', () => {
    const environment = { TSRS_BINARY: broken };
    expect(compilerOf(undefined, environment)).toBe('tsgo');
    expect(compilerOf(undefined, environment)).toBe('tsgo');
    expect(nativeCompilerPath({ compiler: 'tsrs', environment })).toBeUndefined();
    expect(warnings).toEqual([
      `tsrs (TSRS_BINARY) cannot start (${LOADER}); using tsgo, the TypeScript 7 compiler instead.`,
    ]);
  });
});
