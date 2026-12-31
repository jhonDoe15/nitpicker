import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { built, useEngineWorktrees } from './test-support/engine-worktrees.mts';
import { engineKey } from './inputs.mts';
import {
  compileEngine,
  compilerIdentity,
  engineCacheDirectory,
  prepareEngine,
  type BuildOptions,
} from './build-engine.mts';

const project = useTempProjects('shared-engine-');
const HOST = 'test-host';
const NAME = process.platform === 'win32' ? 'nitpicker-engine.exe' : 'nitpicker-engine';
const compiler = () => `rustc test\nhost: ${HOST}\n`;
const environment = {};

const engineWorktrees = useEngineWorktrees('shared-engine-worktrees-');

function worktrees() {
  const { root, other } = engineWorktrees({
    '.github/actions/engine/action.yml':
      "runs:\n  steps:\n    - env:\n        SOURCES: hashFiles('engine/src/**', 'engine/Cargo.toml')\n",
    'engine/src/main.rs': 'original engine',
    'engine/Cargo.toml': 'manifest',
  });
  const compile = vi.fn(({ targetDirectory }: { targetDirectory: string }) => {
    const release = path.join(targetDirectory, HOST, 'release');
    mkdirSync(release, { recursive: true });
    writeFileSync(path.join(release, NAME), 'compiled engine');
  });
  const options: BuildOptions = { mode: 'build', compiler, compile, environment };
  return { root, other, compile, options };
}

describe('an engine shared by worktrees', () => {
  it('builds once and restores into another worktree without sharing writable binary files', () => {
    const { root, other, compile, options } = worktrees();
    const first = built(prepareEngine(root, options));
    const second = built(prepareEngine(other, options));

    expect(compile).toHaveBeenCalledTimes(1);
    expect(readFileSync(second, 'utf8')).toBe('compiled engine');
    writeFileSync(first, 'another cargo build');
    rmSync(second);
    prepareEngine(other, { ...options, mode: 'restore' });
    expect(readFileSync(second, 'utf8')).toBe('compiled engine');
    expect(readFileSync(`${second}.d`, 'utf8')).toContain(
      path.join(other, 'engine/src/main.rs').replaceAll(' ', '\\ '),
    );
  });

  it('keys dirty input contents rather than commits or timestamps', () => {
    const { root, other, compile, options } = worktrees();
    prepareEngine(root, options);
    writeFileSync(path.join(other, 'engine/src/main.rs'), 'changed engine');
    prepareEngine(other, options);
    expect(compile).toHaveBeenCalledTimes(2);
    writeFileSync(path.join(other, 'engine/src/main.rs'), 'original engine');
    prepareEngine(other, options);
    expect(compile).toHaveBeenCalledTimes(2);
  });

  it('does not compile during test setup when no matching binary exists', () => {
    const { root, options, compile } = worktrees();
    expect(prepareEngine(root, { ...options, mode: 'restore' })).toBeUndefined();
    expect(compile).not.toHaveBeenCalled();
    prepareEngine(root, options);
    writeFileSync(path.join(root, 'engine/src/main.rs'), 'changed');
    expect(prepareEngine(root, { ...options, mode: 'restore' })).toBeUndefined();
    expect(compile).toHaveBeenCalledTimes(1);
  });

  it('reuses a binary published while waiting for the build lock', () => {
    const { root, options, compile } = worktrees();
    const lock: NonNullable<BuildOptions['lock']> = (_file, _settings, operation) => {
      const folder = path.join(
        engineCacheDirectory(root),
        'binaries',
        engineKey(root, {}, compiler()),
      );
      mkdirSync(folder, { recursive: true });
      writeFileSync(path.join(folder, NAME), 'another builder');
      return operation();
    };
    const binary = built(prepareEngine(root, { ...options, lock }));
    expect(readFileSync(binary, 'utf8')).toBe('another builder');
    expect(compile).not.toHaveBeenCalled();
  });

  it('does not cache a failed build, and retries it on the next request', () => {
    const { root, options, compile } = worktrees();
    const failed = {
      ...options,
      compile: () => {
        throw new Error('compiler failed');
      },
    };
    expect(() => prepareEngine(root, failed)).toThrow('compiler failed');
    expect(prepareEngine(root, { ...options, mode: 'restore' })).toBeUndefined();
    expect(prepareEngine(root, options)).toBe(path.join(root, 'engine/target/release', NAME));
    expect(compile).toHaveBeenCalledTimes(1);
  });

  it('does not publish a build whose inputs changed while the compiler ran', () => {
    const { root, options, compile } = worktrees();
    const changing = {
      ...options,
      compile: (request: Parameters<typeof compile>[0]) => {
        compile(request);
        writeFileSync(path.join(root, 'engine/src/main.rs'), 'changed during build');
      },
    };
    expect(() => prepareEngine(root, changing)).toThrow('inputs changed');
    writeFileSync(path.join(root, 'engine/src/main.rs'), 'original engine');
    expect(prepareEngine(root, { ...options, mode: 'restore' })).toBeUndefined();
    expect(existsSync(path.join(root, 'engine/target/release', NAME))).toBe(false);
  });
});

describe('the Cargo build used on a cache miss', () => {
  it('builds and executes a small host crate with the real compiler', () => {
    const root = project({
      'engine/Cargo.toml':
        '[package]\nname = "nitpicker-engine"\nversion = "0.0.1"\nedition = "2024"\n',
      'engine/src/main.rs': 'fn main() { println!("engine fixture"); }',
      'engine/Cargo.lock':
        'version = 4\n[[package]]\nname = "nitpicker-engine"\nversion = "0.0.1"\n',
    });
    const identity = compilerIdentity(root, process.env);
    const host = /^host: (\S+)$/mu.exec(identity)?.[1] ?? '';
    const targetDirectory = path.join(root, 'output');
    compileEngine({ root, targetDirectory, environment: process.env, host });
    const binary = path.join(targetDirectory, host, 'release', NAME);
    const output = execFileSync(binary, { encoding: 'utf8', timeout: 10_000 });
    expect(output.trim()).toBe('engine fixture');
  });

  it('reports a failed Cargo invocation', () => {
    const root = project({ 'engine/Cargo.toml': 'invalid manifest' });
    const targetDirectory = path.join(root, 'output');
    expect(() => {
      compileEngine({ root, targetDirectory, environment: process.env, host: HOST });
    }).toThrow('Engine build failed');
  });

  it('rejects compiler identities without a host target', () => {
    const { root, options } = worktrees();
    expect(() => prepareEngine(root, { ...options, compiler: () => 'no host' })).toThrow(
      'did not report its host target',
    );
  });
});
