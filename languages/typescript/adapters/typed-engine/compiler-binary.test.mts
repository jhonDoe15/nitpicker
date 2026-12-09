import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it, vi } from 'vitest';
import { nativeCompilerPath } from './compiler-binary.mts';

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
