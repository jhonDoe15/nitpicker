import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { version as installedTsrsVersion } from 'tsrs';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../shared/head-policy.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  compilerSetting,
  configuredCompiler,
  nativeCompilerPath,
  TSRS_VERSION,
  tsrsBuild,
  tsrsPlatformPackage,
} from './compiler-binary.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-compiler-'));
const apiRoot = path.join(root, 'api');
const platformPackage = `@typescript/typescript-${process.platform}-${process.arch}`;
const compiler = path.join(
  root,
  'node_modules',
  platformPackage,
  'lib',
  process.platform === 'win32' ? 'tsc.exe' : 'tsc',
);
mkdirSync(apiRoot);
writeFileSync(path.join(apiRoot, 'package.json'), '{}');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const STARTS = '#!/bin/sh\nexit 0\n';

describe('the native compiler binary', () => {
  it('is not found when the platform package is not installed', () => {
    expect(nativeCompilerPath({ apiRoot })).toBeUndefined();
  });

  it('is found in a node_modules folder above the API package', () => {
    mkdirSync(path.dirname(compiler), { recursive: true });
    writeFileSync(compiler, '');

    expect(nativeCompilerPath({ apiRoot })).toBe(compiler);
  });

  it('is not looked for when the native API is not installed', () => {
    const empty = path.join(root, 'empty');
    mkdirSync(empty);
    writeFileSync(path.join(empty, 'package.json'), '{}');

    expect(nativeCompilerPath({ tool: { packageRoot: empty } })).toBeUndefined();
  });

  it('names the Windows executable on Windows', async () => {
    vi.resetModules();
    const platform = Object.getOwnPropertyDescriptor(process, 'platform');
    Object.defineProperty(process, 'platform', { value: 'win32' });
    try {
      const isolated = await import('./compiler-binary.mts');
      const windowsRoot = path.join(root, 'windows');
      const windowsCompiler = path.join(
        windowsRoot,
        'node_modules',
        `@typescript/typescript-win32-${process.arch}`,
        'lib',
        'tsc.exe',
      );
      mkdirSync(path.dirname(windowsCompiler), { recursive: true });
      writeFileSync(windowsCompiler, '');
      writeFileSync(path.join(windowsRoot, 'package.json'), '{}');

      expect(isolated.nativeCompilerPath({ apiRoot: windowsRoot })).toBe(windowsCompiler);
    } finally {
      if (platform !== undefined) {
        Object.defineProperty(process, 'platform', platform);
      }
    }
  });
});

describe('the tsrs compiler binary', () => {
  const tsrsRoot = path.join(root, 'tsrs-install');
  const executable = path.join(
    tsrsRoot,
    'node_modules',
    tsrsPlatformPackage(),
    process.platform === 'win32' ? 'tsrs.exe' : 'tsrs',
  );
  mkdirSync(tsrsRoot);
  writeFileSync(path.join(tsrsRoot, 'package.json'), '{}');

  it('is not found when tsrs is not installed', () => {
    expect(nativeCompilerPath({ compiler: 'tsrs', apiRoot: tsrsRoot, environment: {} })).toBe(
      undefined,
    );
  });

  it('is found in the platform package next to the tsrs package', () => {
    mkdirSync(path.join(tsrsRoot, 'node_modules', 'tsrs'), { recursive: true });
    writeFileSync(path.join(tsrsRoot, 'node_modules', 'tsrs', 'package.json'), '{}');
    mkdirSync(path.dirname(executable), { recursive: true });
    writeFileSync(executable, STARTS);
    chmodSync(executable, 0o755);

    expect(nativeCompilerPath({ compiler: 'tsrs', apiRoot: tsrsRoot, environment: {} })).toBe(
      executable,
    );
    expect(nativeCompilerPath({ compiler: 'tsrs', apiRoot: tsrsRoot })).toBe(executable);
    expect(nativeCompilerPath({ compiler: 'tsrs', tool: { packageRoot: tsrsRoot } })).toBe(
      executable,
    );
  });

  it('is the executable TSRS_BINARY names, when that file exists', () => {
    const environment = { TSRS_BINARY: executable };
    expect(nativeCompilerPath({ compiler: 'tsrs', apiRoot: root, environment })).toBe(executable);
    const missing = { TSRS_BINARY: path.join(root, 'missing') };
    expect(nativeCompilerPath({ compiler: 'tsrs', environment: missing })).toBeUndefined();
  });

  it('names the libc build on Linux and none elsewhere', () => {
    expect(tsrsPlatformPackage('darwin')).toBe(`@tsrs/darwin-${process.arch}`);
    expect(tsrsPlatformPackage('linux')).toMatch(/^@tsrs\/linux-\w+-(?:gnu|musl)$/u);
  });

  it('names the musl build when the C library is not glibc', () => {
    const report = vi.spyOn(process.report, 'getReport').mockReturnValue({});
    try {
      expect(tsrsPlatformPackage('linux')).toBe(`@tsrs/linux-${process.arch}-musl`);
    } finally {
      report.mockRestore();
    }
  });

  it('is the version nitpicker is tested with', () => {
    const manifest: unknown = JSON.parse(
      readFileSync(path.join(import.meta.dirname, '../../../../package.json'), 'utf8'),
    );
    expect(fieldOf(fieldOf(manifest, 'dependencies'), 'tsrs')).toBe(TSRS_VERSION);
    expect(installedTsrsVersion).toBe(TSRS_VERSION);
    const usage = readFileSync(path.join(import.meta.dirname, '../../../../docs/usage.md'), 'utf8');
    const pinned = `tsrs@${TSRS_VERSION}`;
    expect(usage.match(/tsrs@[\w.-]+/gu)).toEqual([pinned]);
  });
});

const missingTsrs = { TSRS_BINARY: path.join(root, 'missing-tsrs') };

describe('the configured compiler', () => {
  const policy = path.join(root, 'policy.json');

  it('is the one the policy names', () => {
    writeFileSync(policy, JSON.stringify({ tools: { typescript: { compiler: 'tsrs' } } }));
    expect(configuredCompiler({ [HEAD_POLICY_ENV]: policy, ...missingTsrs })).toBe('tsrs');
    writeFileSync(policy, JSON.stringify({ tools: { typescript: { compiler: 'tsgo' } } }));
    expect(configuredCompiler({ [HEAD_POLICY_ENV]: policy })).toBe('tsgo');
  });

  it('is tsrs by default, and tsgo when no tsrs is installed', () => {
    writeFileSync(policy, JSON.stringify({ tools: { typescript: { engine: 'native' } } }));
    expect(configuredCompiler({ [HEAD_POLICY_ENV]: policy })).toBe('tsrs');
    expect(configuredCompiler({})).toBe('tsrs');
    expect(configuredCompiler(missingTsrs)).toBe('tsgo');
    expect(compilerSetting({ tools: { typescript: { compiler: 'tsc' } } })).toBeUndefined();
  });
});

describe('the tsrs build', () => {
  it('is the installed tsrs version', () => {
    expect(tsrsBuild({})).toBe(`tsrs@${TSRS_VERSION}`);
    expect(tsrsBuild({}, root)).toBe('tsrs@missing');
  });

  it('is the TSRS_BINARY file, its size and change time, when that is set', () => {
    const binary = path.join(root, 'tsrs-build');
    writeFileSync(binary, 'tsrs');
    const build = tsrsBuild({ TSRS_BINARY: binary });
    expect(build.slice(0, build.lastIndexOf(':'))).toBe(`TSRS_BINARY=${binary}@4`);
    expect(Number(build.slice(build.lastIndexOf(':') + 1))).toBeGreaterThan(0);
    expect(tsrsBuild(missingTsrs)).toBe(`TSRS_BINARY=${missingTsrs.TSRS_BINARY}@0:0`);
  });
});
