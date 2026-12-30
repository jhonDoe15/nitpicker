import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { noteReplacedTool } from '../../../core/tooling/native-binary/replaced-tool-notice.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { tsgolintBinary } from '../adapters/oxlint/oxlint-process.mts';
import { typescriptDoctor } from './typescript-doctor.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-doctor-typescript-'));
mkdirSync(path.join(root, 'node_modules', 'dependency'), { recursive: true });
writeFileSync(path.join(root, 'package.json'), '{"name":"p"}');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const EVERY_ANALYZER = new Set(['typescript-typecheck', 'duplicates', 'eslint-lint']);
const TSRS: NitpickerConfig = { tools: { typescript: { compiler: 'tsrs' } } };

function script(name: string, status: number): string {
  const file = path.join(root, name);
  writeFileSync(file, `#!/bin/sh\nexit ${String(status)}\n`, { mode: 0o755 });
  return file;
}

function checks(
  config: NitpickerConfig = {},
  environment: Record<string, string> = {},
  analyzers: ReadonlySet<string> | undefined = EVERY_ANALYZER,
) {
  const found = typescriptDoctor({ projectRoot: root, config, environment, analyzers });
  return new Map(found.map((check) => [check.name, check]));
}

describe('the TypeScript checks of nitpicker doctor', () => {
  it('skips the tools no enabled analyzer uses', () => {
    const found = checks({}, {}, new Set());

    expect(found.get('dependencies')?.status).toBe('ok');
    expect(found.get('type-aware lint')?.status).toBe('skipped');
  });

  it('checks every tool when the analyzers are not known', () => {
    const found = typescriptDoctor({ projectRoot: root, config: {}, environment: {} });

    expect(found.find(({ name }) => name === 'type-aware lint')?.status).toBe('ok');
  });

  it('leaves tsgolint out when ESLint lints', () => {
    const found = checks({ tools: { eslint: { engine: 'eslint' } } });

    expect(found.get('type-aware lint')?.found).toBe('ESLint lints instead');
  });

  it.skipIf(process.platform === 'win32')('follows the compiler a run would take', () => {
    const working = { TSRS_BINARY: script('tsrs', 0) };
    const broken = { TSRS_BINARY: script('broken-tsrs', 3) };

    expect(checks(TSRS, working).get('TypeScript compiler')?.status).toBe('ok');
    expect(checks({}, working).get('TypeScript compiler')?.found).toBe(
      `tsrs at ${working.TSRS_BINARY}`,
    );
    expect(checks(TSRS, broken).get('TypeScript compiler')?.status).toBe('problem');
    expect(checks({}, broken).get('TypeScript compiler')).toEqual({
      name: 'TypeScript compiler',
      status: 'replaced',
      found: 'tsrs (TSRS_BINARY) cannot start (exited with status 3); tsgo is used',
      override: '"tools.typescript.compiler" in the config',
    });
  });

  it.skipIf(process.platform === 'win32')('names the linter of the type-aware rules', () => {
    const working = { TSRS_BINARY: script('tsrs', 0) };
    const chosen = { tools: { eslint: { typedLinter: 'tsrs' } } };
    const tsgolint = { tools: { eslint: { typedLinter: 'tsgolint' } } };

    expect(checks(tsgolint, working).get('type-aware lint')?.found).toBe(
      `tsgolint at ${tsgolintBinary()}`,
    );
    const engine = { ...working, NITPICKER_ENGINE: script('engine', 0) };
    const engineless = { ...working, NITPICKER_ENGINE: 'off' };
    expect(checks({}, engine).get('type-aware lint')?.found).toBe(`tsrs at ${working.TSRS_BINARY}`);
    expect(checks(chosen, engineless).get('type-aware lint')?.found).toBe(
      `tsrs at ${working.TSRS_BINARY}`,
    );
    expect(checks({}, engineless).get('type-aware lint')?.found).toBe(
      'the engine that drops wrong reports of the linter inside tsrs is missing; tsgolint is used',
    );
    expect(checks(chosen, { TSRS_BINARY: '/missing' }).get('type-aware lint')).toEqual({
      name: 'type-aware lint',
      status: 'replaced',
      found: 'no tsrs build is installed; tsgolint is used',
      override: '"tools.eslint.typedLinter" in the config',
    });
  });

  it('shows a tool that was replaced', () => {
    noteReplacedTool('tsrs (tsrs-test)', 'old library', 'the static musl build');
    const working = { TSRS_BINARY: script('tsrs', 0) };

    expect(checks(TSRS, working).get('TypeScript compiler')).toEqual({
      name: 'TypeScript compiler',
      status: 'replaced',
      found: 'tsrs (tsrs-test) cannot start (old library); using the static musl build instead.',
      override: '"tools.typescript.compiler" in the config',
    });
  });
});

describe('the versions nitpicker doctor reads for TypeScript', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  function installed(project: string, name: string, version: string): void {
    mkdirSync(path.join(project, 'node_modules', name), { recursive: true });
    writeFileSync(
      path.join(project, 'node_modules', name, 'package.json'),
      JSON.stringify({ name, version }),
    );
  }

  function versionsOf(typescript: string, vitest: string) {
    const project = mkdtempSync(path.join(root, 'versions-'));
    writeFileSync(path.join(project, 'package.json'), '{"devDependencies":{"vitest":"*"}}');
    installed(project, 'typescript', typescript);
    installed(project, 'vitest', vitest);
    installed(project, 'mocha', '9.0.0');
    const found = typescriptDoctor({ projectRoot: project, config: {}, environment: {} });
    return new Map(found.map((check) => [check.name, check]));
  }

  it('refuses a version below the floor, also as a prerelease of the floor', () => {
    expect(versionsOf('5.0.0-beta', '3.1.0').get('TypeScript')?.status).toBe('problem');
    expect(versionsOf('5.7.2', '3.1.0').get('Vitest')?.status).toBe('problem');
    expect(versionsOf('5.7.2', '3.2.0').get('Vitest')?.status).toBe('ok');
  });

  it('names the Node.js an older TypeScript needs where nitpicker cannot redirect to its own', () => {
    vi.spyOn(process, 'versions', 'get').mockReturnValue({ ...process.versions, node: '20.0.0' });
    const found = versionsOf('5.0.4', '3.2.0').get('TypeScript');

    expect([found?.status, found?.found.replace(/\(.*\)/u, '(folder)')]).toEqual([
      'problem',
      '5.0.4 (folder); below 5.7 nitpicker needs Node.js 22.19 or newer',
    ]);
  });

  it('checks no package for a test runner nitpicker does not version', () => {
    const project = mkdtempSync(path.join(root, 'node-runner-'));
    writeFileSync(path.join(project, 'package.json'), '{}');
    const config = { tools: { tests: { runner: 'node' } } };
    const found = typescriptDoctor({ projectRoot: project, config, environment: {} });

    expect(
      found.filter(({ name }) => ['test runner', 'Vitest', 'Jest', 'Mocha'].includes(name)),
    ).toEqual([
      {
        name: 'test runner',
        status: 'ok',
        found: 'node',
        override: '"tools.tests.runner" in the config',
      },
    ]);
  });

  it('leaves out a test runner the project does not run its tests with', () => {
    const found = versionsOf('5.9.3', '4.1.11');

    expect(found.get('test runner')?.found).toBe('vitest');
    expect(found.has('Mocha')).toBe(false);
  });
});
