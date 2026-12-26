import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { createGoContext } from '../go-steps.mts';
import type { Spawn } from '../go-types.mts';
import { lintCommand, newerToolchain, sourceHash, toolCommand } from './go-tools.mts';

describe('the toolchain the lint program builds with', () => {
  it.each([
    ['go1.26.3', undefined],
    ['go1.27.0', undefined],
    ['go1.27rc1', undefined],
    ['go1.28', 'go1.28'],
    ['go1.28.0', 'go1.28.0'],
    ['go1.28rc1', 'go1.28rc1'],
    ['go1.28.0 X:nocoverageredesign', 'go1.28.0'],
    ['go2.0.1', 'go2.0.1'],
    ['devel go1.29-0123abcd Mon Jan 1 00:00:00 2027 +0000', undefined],
    ['', undefined],
  ])('reads %j as %j', (version, toolchain) => {
    expect(newerToolchain(version)).toBe(toolchain);
  });
});

describe('the cache key of a Go program', () => {
  const { temporaryRoot } = useGitFixtures();

  function program() {
    const root = temporaryRoot('go-source-');
    const files: [string, string][] = [
      ['main.go', 'package main\n'],
      ['catalog/catalog.go', 'package catalog\n'],
      ['fixtures/a/a.go', 'package a\n'],
      ['main_test.go', 'package main\n'],
    ];
    for (const [name, text] of files) {
      mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
      writeFileSync(path.join(root, name), text);
    }
    return root;
  }

  it('changes with a source file in a subfolder', () => {
    const root = program();
    const before = sourceHash(root, '');
    writeFileSync(path.join(root, 'catalog/catalog.go'), 'package catalog\n\nvar changed = 1\n');
    expect(sourceHash(root, '')).not.toBe(before);
  });

  it('ignores fixtures and Go tests', () => {
    const root = program();
    const before = sourceHash(root, '');
    writeFileSync(path.join(root, 'fixtures/a/a.go'), 'package a\n\nvar changed = 1\n');
    writeFileSync(path.join(root, 'main_test.go'), 'package main\n\nvar changed = 1\n');
    expect(sourceHash(root, '')).toBe(before);
  });
});

describe('installing the Go tools', () => {
  const { temporaryRoot } = useGitFixtures();

  function contextWith(cacheHome: string, goVersion = 'go1.27.0') {
    const calls: { args: readonly string[]; toolchain: string | undefined }[] = [];
    const spawn: Spawn = (_program, args, { env }) => {
      calls.push({ args, toolchain: env?.['GOTOOLCHAIN'] });
      const output = args.includes('-o') ? args[args.indexOf('-o') + 1] : undefined;
      const installed = env?.['GOBIN'];
      if (installed !== undefined) {
        writeFileSync(path.join(installed, 'gofumpt'), '');
      }
      if (output !== undefined) {
        writeFileSync(output, '');
      }
      return { status: 0, stdout: args[0] === 'env' ? `${goVersion}\n` : '' };
    };
    const projectRoot = temporaryRoot('go-project-');
    const context = createGoContext({
      projectRoot,
      reportRoot: projectRoot,
      spawn,
      environment: { XDG_CACHE_HOME: cacheHome },
    });
    return { calls, context };
  }

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('installs a tool once, and reuses it afterwards', () => {
    const { calls, context } = contextWith(temporaryRoot('go-cache-'));
    const first = toolCommand(context, 'gofumpt');
    expect(toolCommand(context, 'gofumpt')).toEqual(first);
    expect(calls.map(({ args }) => args[0])).toEqual(['install']);
  });

  it('fails with the installer error when the install leaves no tool behind', () => {
    const projectRoot = temporaryRoot('go-project-');
    const context = createGoContext({
      projectRoot,
      reportRoot: projectRoot,
      spawn: () => ({ status: 1, stdout: '', stderr: 'no network' }),
      environment: { XDG_CACHE_HOME: temporaryRoot('go-cache-') },
    });

    let thrown: unknown;
    try {
      toolCommand(context, 'gofumpt');
    } catch (error) {
      thrown = error;
    }
    expect([fieldOf(thrown, 'rule'), fieldOf(thrown, 'message')]).toEqual([
      'go-tool-install-failed',
      'go install exited 1:\nno network',
    ]);
  });

  it('refuses a tool it has no version for', () => {
    const { context } = contextWith(temporaryRoot('go-cache-'));
    expect(() => toolCommand(context, 'gofmt2')).toThrow('gofmt2 is not a known Go tool');
  });

  it('fails when the cache folder cannot be written', () => {
    const blocked = path.join(temporaryRoot('go-cache-'), 'file');
    writeFileSync(blocked, '');
    const { context } = contextWith(blocked);
    vi.stubEnv('TMPDIR', blocked);
    expect(() => toolCommand(context, 'gofumpt')).toThrow('ENOTDIR');
  });

  it.each([
    ['go1.27.0', undefined],
    ['go1.99.1', 'go1.99.1'],
  ])('builds the lint program for %s with the toolchain %s', (version, toolchain) => {
    const { calls, context } = contextWith(temporaryRoot('go-cache-'), version);
    lintCommand(context);
    expect(calls.at(-1)?.toolchain).toBe(toolchain);
  });
});
