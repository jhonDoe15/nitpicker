import { chmodSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../core/test-support/temporary-roots.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import type { ProfiledAnalyzer } from '../../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { entry } from '../entry.mts';
import { createRustAnalyzers } from './rust-analyzer.mts';

function isProfiled(value: unknown): value is ProfiledAnalyzer {
  return typeof fieldOf(value, 'createInvocation') === 'function';
}

const temporaryRoot = temporaryRootMaker('rust-analyzer-');

afterEach(() => {
  vi.unstubAllEnvs();
});

const FAKE_CARGO = [
  `#!${process.execPath}`,
  "const versions = { '--version': 'cargo 1.90.0', clippy: 'clippy 0.1.90' };",
  'const version = versions[process.argv[2]];',
  'if (version === undefined) process.exit(1);',
  "process.stdout.write(version + '\\n');",
].join('\n');

describe('createRustAnalyzers', () => {
  it('runs the rust-analysis command of the CLI in the tool root', () => {
    const [analyzer] = createRustAnalyzers();

    const invocation = analyzer?.createInvocation({ projectRoot: '/work', toolRoot: '/tool' });

    expect([
      analyzer?.name,
      invocation?.command,
      invocation?.args.slice(1),
      invocation?.cwd,
    ]).toEqual(['rust', process.execPath, ['rust-analysis', '--project-root', '/work'], '/tool']);
    expect(path.basename(invocation?.args[0] ?? '')).toMatch(/^cli\.m[jt]s$/u);
  });

  it('is told the live project beside the temporary checkout it analyzes', () => {
    const [analyzer] = createRustAnalyzers();

    const invocation = analyzer?.createInvocation({
      projectRoot: '/tmp/head',
      liveProjectRoot: '/work',
      toolRoot: '/tool',
    });

    expect(invocation?.args.slice(2)).toEqual([
      '--project-root',
      '/tmp/head',
      '--live-root',
      '/work',
    ]);
  });

  it('names the versions of cargo, clippy and rustfmt, and the tools that are missing', () => {
    const bin = temporaryRoot();
    writeFiles(bin, { cargo: FAKE_CARGO });
    chmodSync(path.join(bin, 'cargo'), 0o755);
    vi.stubEnv('PATH', bin);
    const [analyzer] = createRustAnalyzers();

    const version = analyzer?.resolveVersion(temporaryRoot());

    expect(version).toBe('cargo 1.90.0 clippy 0.1.90 cargo fmt missing');
  });

  it('runs each part of the analysis through the --part option of the command', () => {
    const [, tests] = createRustAnalyzers();

    const invocation = tests?.createInvocation({ projectRoot: '/work', toolRoot: '/tool' });

    expect([tests?.name, invocation?.args.slice(1)]).toEqual([
      'rust-tests',
      ['rust-analysis', '--project-root', '/work', '--part', 'rust-tests'],
    ]);
  });

  it('is told which projects inside this one have a run of their own', () => {
    function argumentsFor(config: NitpickerConfig) {
      return createRustAnalyzers()
        .slice(0, 1)
        .map((analyzer) => entry.configureAnalyzer(analyzer, config))
        .filter(isProfiled)
        .flatMap(
          (analyzer) => analyzer.createInvocation({ projectRoot: '/work', toolRoot: '/tool' }).args,
        );
    }

    const args = argumentsFor({ preset: 'rust', nestedProjects: ['crates/a'] });

    expect(args[args.indexOf('--nested-projects') + 1]).toBe('["crates/a"]');
    expect(argumentsFor({ preset: 'rust' })).not.toContain('--nested-projects');
  });

  it('also probes the tools its own part needs', () => {
    const bin = temporaryRoot();
    writeFiles(bin, { cargo: FAKE_CARGO });
    chmodSync(path.join(bin, 'cargo'), 0o755);
    vi.stubEnv('PATH', bin);
    const [, tests] = createRustAnalyzers();

    const version = tests?.resolveVersion(temporaryRoot());

    expect(version).toBe(
      'cargo 1.90.0 clippy 0.1.90 cargo fmt missing cargo llvm-cov missing cargo nextest missing',
    );
  });
});
