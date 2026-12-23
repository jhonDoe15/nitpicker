import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { afterAll, describe, expect, it } from 'vitest';
import { runCli } from '../cli.mts';

const roots: string[] = [];

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

function project(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-doctor-'));
  roots.push(root);
  for (const [name, content] of Object.entries(files)) {
    writeFileSync(path.join(root, name), content);
  }
  const git = (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=a', '-c', 'user.email=a@b.invalid', ...args], {
      cwd: root,
    });
  git('init', '-q', '-b', 'main');
  git('add', '-A');
  git('commit', '-qm', 'base');
  git('checkout', '-q', '-b', 'change');
  return root;
}

async function doctor(root: string, environment: NodeJS.ProcessEnv = {}, ...rest: string[]) {
  let text = '';
  const write = (chunk: string) => {
    text += chunk;
    return true;
  };
  const exitCode = await runCli({
    arguments_: ['doctor', ...rest],
    currentProjectRoot: root,
    environment: { PATH: process.env['PATH'], ...environment },
    stdout: { write },
    stderr: { write },
  });
  return { exitCode, text };
}

function lineOf(text: string, name: string): string {
  return text.split('\n').find((line) => line.slice(9).startsWith(`${name} `)) ?? '';
}

const GO_PROJECT = { 'nitpicker.config.json': '{"preset":"go"}', 'go.mod': 'module m\n' };

describe('nitpicker doctor', () => {
  it('lists what a run would find and names the setting that changes it', async () => {
    const { text } = await doctor(project(GO_PROJECT), {
      NITPICKER_ENGINE: 'off',
      NITPICKER_CACHE_AUTH_HEADER: 'Authorization: secret',
    });

    expect(lineOf(text, 'config')).toContain('nitpicker.config.json, preset go');
    expect(lineOf(text, 'base')).toContain('main');
    expect(lineOf(text, 'engine')).toMatch(/^skipped .*turned off.*NITPICKER_ENGINE/u);
    expect(lineOf(text, 'variables set')).toContain('NITPICKER_CACHE_AUTH_HEADER');
    expect(text).not.toContain('secret');
    expect(lineOf(text, 'go')).not.toBe('');
  });

  it('exits 2 and says which setting is wrong', async () => {
    const root = project(GO_PROJECT);
    const { exitCode, text } = await doctor(root, { NITPICKER_ENGINE: path.join(root, 'none') });

    expect(exitCode).toBe(2);
    expect(lineOf(text, 'environment')).toMatch(/^problem .*is not a file/u);
    expect(text).toContain('to fix before a run.');
  });

  it('stops at a config that cannot be read', async () => {
    const { exitCode, text } = await doctor(project({ 'nitpicker.config.json': '{' }));

    expect(exitCode).toBe(2);
    expect(text).toContain('is not valid JSON');
    expect(text).toContain('1 problem to fix before a run.');
  });

  it('reports missing dependencies of a TypeScript project', async () => {
    const { exitCode, text } = await doctor(project({ 'package.json': '{"name":"p"}' }));

    expect(exitCode).toBe(2);
    expect(lineOf(text, 'dependencies')).toMatch(/^problem .*node_modules is missing/u);
    expect(lineOf(text, 'TypeScript compiler')).not.toBe('');
  });

  it('checks the toolchains of Rust and Python projects', async () => {
    const rust = await doctor(
      project({ 'nitpicker.config.json': '{"preset":"rust"}', 'Cargo.toml': '' }),
    );
    const python = await doctor(
      project({ 'nitpicker.config.json': '{"preset":"python"}', 'pyproject.toml': '' }),
    );

    expect(lineOf(rust.text, 'cargo')).not.toBe('');
    expect(lineOf(python.text, 'Python environment')).toContain('path');
  });

  it('prints help and refuses other arguments', async () => {
    const root = project(GO_PROJECT);

    expect((await doctor(root, {}, '--help')).text).toContain('Usage: nitpicker doctor');
    expect((await doctor(root, {}, '--json')).text).toContain('Unknown argument: --json');
  });
});
