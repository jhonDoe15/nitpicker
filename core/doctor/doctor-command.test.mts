import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli } from '../cli.mts';
import { runGit } from '../diff/git/repository/command.mts';
import { useGitFixtures } from '../diff/git/test-support/git-repository.mts';

const git = useGitFixtures();

function project(files: Record<string, string>): string {
  const { root } = git.createGitRepository(files, { prefix: 'nitpicker-doctor-' });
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

  it('reports a base that does not resolve', async () => {
    const { exitCode, text } = await doctor(
      project({ ...GO_PROJECT, 'nitpicker.config.json': '{"preset":"go","base":"origin/nope"}' }),
    );

    expect(exitCode).toBe(2);
    expect(lineOf(text, 'base')).toMatch(/^problem .*Cannot resolve base ref "origin\/nope"/u);
  });

  it.skipIf(process.platform === 'win32')('exits 0 when a run can go ahead', async () => {
    const root = project({ 'nitpicker.config.json': '{"preset":"python"}', 'pyproject.toml': '' });
    runGit(root, ['checkout', '--quiet', '-b', 'work']);
    const bin = path.join(root, 'bin');
    mkdirSync(bin);
    for (const tool of ['python3', 'ruff', 'coverage']) {
      writeFileSync(path.join(bin, tool), '#!/bin/sh\necho Python 3.13.1\n', { mode: 0o755 });
    }

    const { exitCode, text } = await doctor(root, {
      NITPICKER_ENGINE: 'off',
      PATH: `${bin}${path.delimiter}${process.env['PATH'] ?? ''}`,
    });

    expect(text).toContain('A run can go ahead.');
    expect(exitCode).toBe(0);
  });

  it('refuses the top folder of a monorepo, as other one-project commands do', async () => {
    const root = project({
      'nitpicker.config.json': '{"projects":["a","b"]}',
      'a/package.json': '{"name":"a"}',
      'b/package.json': '{"name":"b"}',
    });

    const { exitCode, text } = await doctor(root);

    expect(exitCode).toBe(2);
    expect(text).toContain('"doctor" works on one project');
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

describe('nitpicker doctor in other places', () => {
  it('finds the project from the folder it is run in', async () => {
    let text = '';
    const exitCode = await runCli({
      arguments_: ['doctor'],
      workingDirectory: project(GO_PROJECT),
      environment: { PATH: process.env['PATH'] },
      stdout: {
        write: (chunk: string) => {
          text += chunk;
          return true;
        },
      },
    });

    expect(exitCode).toBe(2);
    expect(text).toContain('preset go');
  });

  it('gives a preset without checks of its own the common ones', async () => {
    const { text } = await doctor(
      project({ 'nitpicker.config.json': '{"preset":"kotlin"}', 'build.gradle.kts': '' }),
    );

    expect(lineOf(text, 'config')).toContain('preset kotlin');
  });
});
