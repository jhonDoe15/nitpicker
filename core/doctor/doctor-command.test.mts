import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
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
  const found = text.split('\n').find((line) => line.slice(9).startsWith(`${name} `)) ?? '';
  return found.replaceAll(/ {2,}/gu, ' | ');
}

function summaryOf(text: string): string {
  return text.trimEnd().split('\n').at(-1) ?? '';
}

function changedWith(setting: string): string {
  return `(change with ${setting})`;
}

const CONFIG_OVERRIDE = changedWith('"preset" in nitpicker.config.json');
const BASE_OVERRIDE = changedWith('--base <ref>, or "base" in the config');
const HELP =
  'Usage: nitpicker doctor [--help]\n\n' +
  'Checks what a run would find in this project, replace or skip, without running any analyzer.\n' +
  'In a monorepo, run it in a project folder. It may download a static build of a tool that a\n' +
  'run would download too. It exits 0 when a run can go ahead, and 2 when a check is a problem.\n';

const GO_PROJECT = { 'nitpicker.config.json': '{"preset":"go"}', 'go.mod': 'module m\n' };

describe('nitpicker doctor', () => {
  it('lists what a run would find and names the setting that changes it', async () => {
    const { text } = await doctor(project(GO_PROJECT), {
      NITPICKER_ENGINE: 'off',
      NITPICKER_CACHE_AUTH_HEADER: 'Authorization: secret',
    });

    expect(lineOf(text, 'config')).toBe(
      `ok | config | nitpicker.config.json, preset go | ${CONFIG_OVERRIDE}`,
    );
    expect(lineOf(text, 'base')).toBe(
      'problem | base | No base found: no remote, and you are on main. Pass --base <ref>, ' +
        `set "base" in nitpicker.config.json, or run nitpicker --all to check the whole project. | ${BASE_OVERRIDE}`,
    );
    expect(lineOf(text, 'engine')).toBe(
      'skipped | engine | turned off by NITPICKER_ENGINE; the rules that run on the engine do not run | ' +
        changedWith('NITPICKER_ENGINE'),
    );
    expect(lineOf(text, 'variables set')).toBe(
      'ok | variables set | NITPICKER_CACHE_AUTH_HEADER, NITPICKER_ENGINE',
    );
    expect(text).not.toContain('secret');
    expect(lineOf(text, 'go')).not.toBe('');
  });

  it('reports a base that does not resolve', async () => {
    const { exitCode, text } = await doctor(
      project({ ...GO_PROJECT, 'nitpicker.config.json': '{"preset":"go","base":"origin/nope"}' }),
    );

    expect(exitCode).toBe(2);
    expect(lineOf(text, 'base')).toBe(
      'problem | base | Cannot resolve base ref "origin/nope". The repository has no remote to fetch ' +
        'it from: pass a local branch, tag or commit that HEAD shares history with.',
    );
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

    expect(summaryOf(text)).toBe('A run can go ahead.');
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
    expect(text).toBe(
      `nitpicker: "doctor" works on one project, and ${realpathSync(root)} is a monorepo of 2 projects (a, b). ` +
        'Run it in a project folder (cd a && nitpicker doctor ...), or set "projects": [] in the root ' +
        'nitpicker.config.json to gate the repository as one project.\n',
    );
  });

  it('exits 2 and says which setting is wrong', async () => {
    const root = project(GO_PROJECT);
    const { exitCode, text } = await doctor(root, { NITPICKER_ENGINE: path.join(root, 'none') });

    expect(exitCode).toBe(2);
    expect(lineOf(text, 'environment')).toBe(
      `problem | environment | NITPICKER_ENGINE is "${path.join(root, 'none')}", which is not a file. ` +
        'Set it to the path of a nitpicker engine binary, to "off" to run without the engine, ' +
        'or unset it to use the packaged one.',
    );
    expect(summaryOf(text)).toBe('3 problems to fix before a run.');
  });

  it('stops at a config that cannot be read', async () => {
    const root = project({ 'nitpicker.config.json': '{' });
    const { exitCode, text } = await doctor(root);

    expect(exitCode).toBe(2);
    expect(text).toBe(
      `nitpicker doctor: ${realpathSync(root)}\n\n` +
        "problem  config  nitpicker.config.json is not valid JSON: Expected property name or '}' " +
        'in JSON at position 1 (line 1 column 2)\n\n' +
        '1 problem to fix before a run.\n',
    );
  });

  it('reports missing dependencies of a TypeScript project', async () => {
    const root = project({ 'package.json': '{"name":"p"}' });
    const { exitCode, text } = await doctor(root);
    const folder = realpathSync(root);

    expect(exitCode).toBe(2);
    expect(lineOf(text, 'dependencies')).toBe(
      `problem | dependencies | Dependencies are not installed: ${path.join(folder, 'node_modules')} ` +
        `is missing. Run \`npm install\` in ${folder} first.`,
    );
    expect(lineOf(text, 'TypeScript compiler')).not.toBe('');
  });

  it('checks the toolchains of a Rust project', async () => {
    const { text } = await doctor(
      project({ 'nitpicker.config.json': '{"preset":"rust"}', 'Cargo.toml': '' }),
    );

    expect(lineOf(text, 'cargo')).not.toBe('');
  });

  it('checks the environment of a Python project', async () => {
    const { text } = await doctor(
      project({ 'nitpicker.config.json': '{"preset":"python"}', 'pyproject.toml': '' }),
    );

    expect(lineOf(text, 'Python environment')).toMatch(
      /^(?:ok|problem) \| Python environment \| path(?:: [^|]+)? \| \(change with "python\.environment" in the config\)$/u,
    );
  });

  it('prints help and refuses other arguments', async () => {
    const root = project(GO_PROJECT);

    expect((await doctor(root, {}, '--help')).text).toBe(HELP);
    expect((await doctor(root, {}, '--json')).text).toBe(
      'nitpicker failed: Unknown argument: --json. Usage: nitpicker doctor [--help]\n',
    );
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
    expect(lineOf(text, 'config')).toBe(
      `ok | config | nitpicker.config.json, preset go | ${CONFIG_OVERRIDE}`,
    );
  });

  it('gives a preset without checks of its own the common ones', async () => {
    const { text } = await doctor(
      project({ 'nitpicker.config.json': '{"preset":"kotlin"}', 'build.gradle.kts': '' }),
    );

    expect(lineOf(text, 'config')).toBe(
      `ok | config | nitpicker.config.json, preset kotlin | ${CONFIG_OVERRIDE}`,
    );
  });
});
