import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../test-support/scratch.mts';
import { installFakePoetry } from '../test-support/fake-toolchain.mts';
import { detectEnvironment, openEnvironment } from '../typed/environment/environment-views.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

function touch(root: string, relative: string): void {
  scratch.write(root, { [relative]: '' });
}

describe('environment detection', () => {
  it('prefers uv.lock, then poetry.lock, then .venv, then the PATH', () => {
    const root = scratch.directory();
    expect(detectEnvironment(root)).toEqual({ kind: 'path' });

    touch(root, '.venv/bin/python');
    expect(detectEnvironment(root)).toEqual({ kind: 'venv', directory: path.join(root, '.venv') });

    touch(root, 'poetry.lock');
    expect(detectEnvironment(root)).toEqual({ kind: 'poetry' });

    touch(root, 'uv.lock');
    expect(detectEnvironment(root)).toEqual({ kind: 'uv' });
  });

  it('detects a member of a uv workspace by the lock file of the workspace root', () => {
    const root = scratch.directory();
    touch(root, 'uv.lock');
    touch(root, 'pyproject.toml');
    writeFileSync(path.join(root, 'pyproject.toml'), '[tool.uv.workspace]\nmembers = ["app"]\n');
    mkdirSync(path.join(root, 'app'));

    expect(detectEnvironment(path.join(root, 'app'))).toEqual({ kind: 'uv' });
  });

  it('ignores the lock file of an enclosing directory that is not a uv workspace', () => {
    const root = scratch.directory();
    touch(root, 'uv.lock');
    touch(root, 'app/.venv/bin/python');

    expect(detectEnvironment(path.join(root, 'app'))).toEqual({
      kind: 'venv',
      directory: path.join(root, 'app/.venv'),
    });
  });

  it.each(['uv', 'poetry', 'path'])('lets the setting name the %s environment', (name) => {
    const root = scratch.directory();
    touch(root, 'uv.lock');

    expect(detectEnvironment(root, name)).toEqual({ kind: name });
  });

  it('treats any other setting as a virtual environment directory in the project', () => {
    const root = scratch.directory();
    touch(root, 'uv.lock');

    expect(detectEnvironment(root, 'envs/ci')).toEqual({
      kind: 'venv',
      directory: path.join(root, 'envs/ci'),
    });
  });
});

describe('opening an environment', () => {
  it('launches tools from the virtual environment and puts it first on the PATH', () => {
    const root = scratch.directory();
    touch(root, '.venv/bin/ruff');
    scratch.setEnvironment('PATH', '/usr/bin');

    const launcher = openEnvironment({ kind: 'venv', directory: path.join(root, '.venv') }, root);

    expect(launcher.description).toBe('virtualenv');
    expect(launcher.launch('ruff', ['check'])).toEqual({
      command: path.join(root, '.venv/bin/ruff'),
      args: ['check'],
      env: {
        VIRTUAL_ENV: path.join(root, '.venv'),
        PATH: `${path.join(root, '.venv/bin')}${path.delimiter}/usr/bin`,
      },
    });
    expect(launcher.launch('black', []).command).toBe('black');
  });

  it('runs a tool named outside the bin folder of a virtual environment as it is named', () => {
    const root = scratch.directory();
    touch(root, '.venv/bin/ruff');
    touch(root, '.venv/activate');
    scratch.setEnvironment('PATH', '/usr/bin');

    const launcher = openEnvironment({ kind: 'venv', directory: path.join(root, '.venv') }, root);

    expect(launcher.launch('../activate', ['x'])).toEqual({
      command: '../activate',
      args: ['x'],
      env: {
        VIRTUAL_ENV: path.join(root, '.venv'),
        PATH: `${path.join(root, '.venv/bin')}${path.delimiter}/usr/bin`,
      },
    });
  });

  it('reports a virtual environment that does not exist', () => {
    const root = scratch.directory();

    expect(() =>
      openEnvironment({ kind: 'venv', directory: path.join(root, 'nope') }, root),
    ).toThrow(`No Python environment at ${path.join(root, 'nope')}`);
    expect(() =>
      openEnvironment({ kind: 'venv', directory: path.join(root, 'nope') }, root),
    ).toThrow('"python.environment"');
  });

  it('launches tools from the PATH, python as python3', () => {
    const launcher = openEnvironment({ kind: 'path' }, '/project');

    expect(launcher.description).toBe('PATH');
    expect(launcher.launch('ruff', ['--version'])).toEqual({
      command: 'ruff',
      args: ['--version'],
      env: {},
    });
    expect(launcher.launch('python', ['-c', 'x']).command).toBe(
      process.platform === 'win32' ? 'python' : 'python3',
    );
  });

  it('launches tools through uv run in the project without syncing it', () => {
    const root = scratch.directory();
    touch(root, '.venv/pyvenv.cfg');
    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', undefined);

    const launcher = openEnvironment({ kind: 'uv' }, root);

    expect(launcher.description).toBe('uv');
    expect(launcher.launch('coverage', ['run', '-m', 'pytest'])).toEqual({
      command: 'uv',
      args: ['run', '--project', root, '--no-sync', '--', 'coverage', 'run', '-m', 'pytest'],
      env: {},
    });
  });

  it('uses the environment of the workspace root for a member', () => {
    const root = scratch.directory();
    touch(root, '.venv/pyvenv.cfg');
    touch(root, 'uv.lock');
    writeFileSync(path.join(root, 'pyproject.toml'), '[tool.uv.workspace]\nmembers = ["app"]\n');
    mkdirSync(path.join(root, 'app'));
    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', undefined);

    const launcher = openEnvironment({ kind: 'uv' }, path.join(root, 'app'));

    expect(launcher.launch('ruff', []).args.slice(0, 3)).toEqual([
      'run',
      '--project',
      path.join(root, 'app'),
    ]);
  });

  it('does not take an unrelated environment of a parent directory for the uv one', () => {
    const root = scratch.directory();
    touch(root, '.venv/pyvenv.cfg');
    mkdirSync(path.join(root, 'app'));
    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', undefined);

    expect(() => openEnvironment({ kind: 'uv' }, path.join(root, 'app'))).toThrow(
      `uv has no environment at ${path.join(root, 'app/.venv')}`,
    );
  });

  it('honours UV_PROJECT_ENVIRONMENT', () => {
    const root = scratch.directory();
    touch(root, 'elsewhere/pyvenv.cfg');
    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', 'elsewhere');

    expect(openEnvironment({ kind: 'uv' }, root).description).toBe('uv');

    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', 'missing');
    expect(() => openEnvironment({ kind: 'uv' }, root)).toThrow('uv has no environment');
  });

  it('asks the user to sync when uv has no environment', () => {
    const root = scratch.directory();
    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', '');

    expect(() => openEnvironment({ kind: 'uv' }, path.join(root, 'app'))).toThrow(
      /run `uv sync` first .*"python\.environment"/,
    );
  });

  it('uses the environment poetry reports', () => {
    const root = scratch.directory();
    touch(root, 'venv/bin/pytest');
    const tools = scratch.directory();
    installFakePoetry(tools, path.join(root, 'venv'));
    scratch.setEnvironment('PATH', `${tools}${path.delimiter}${process.env['PATH'] ?? ''}`);

    const launcher = openEnvironment({ kind: 'poetry' }, root);

    expect(launcher.description).toBe('poetry');
    expect(launcher.launch('pytest', []).command).toBe(path.join(root, 'venv/bin/pytest'));
  });

  it('reports a poetry project without an environment', () => {
    const root = scratch.directory();
    const tools = scratch.directory();
    installFakePoetry(tools, '');
    scratch.setEnvironment('PATH', tools);

    expect(() => openEnvironment({ kind: 'poetry' }, root)).toThrow(
      `poetry has no environment for ${root}: run \`poetry install\` first`,
    );
  });

  it('reports a missing poetry binary', () => {
    const root = scratch.directory();
    scratch.setEnvironment('PATH', scratch.directory());

    expect(() => openEnvironment({ kind: 'poetry' }, root)).toThrow(
      `poetry is not installed, so its environment for ${root} cannot be found: install poetry with \`pipx install poetry\` or \`pip install poetry\`, or set "python.environment"`,
    );
  });

  it('names how to install uv when it is missing and has no environment', () => {
    const root = scratch.directory();
    scratch.setEnvironment('UV_PROJECT_ENVIRONMENT', '');
    scratch.setEnvironment('PATH', scratch.directory());

    expect(() => openEnvironment({ kind: 'uv' }, root)).toThrow(
      `uv has no environment at ${path.join(root, '.venv')}: run \`uv sync\` first (or set UV_PROJECT_ENVIRONMENT, or set "python.environment"); uv is not installed, install uv with \`curl -LsSf https://astral.sh/uv/install.sh | sh\` or \`pip install uv\``,
    );
  });
});

describe('opening an environment the project only declares', () => {
  it('falls back to the .venv of the project when its manager is not installed', () => {
    const root = scratch.directory();
    touch(root, '.venv/bin/ruff');

    const launcher = openEnvironment({ kind: 'pipenv', detected: true }, root, () => ({
      status: null,
      stdout: '',
      stderr: '',
      error: { code: 'ENOENT' },
    }));

    expect(launcher.launch('ruff', []).command).toBe(path.join(root, '.venv/bin/ruff'));
  });

  it('puts only the environment on a PATH that is not set', () => {
    const root = scratch.directory();
    touch(root, '.venv/bin/ruff');
    scratch.setEnvironment('PATH', undefined);

    const launcher = openEnvironment({ kind: 'venv', directory: path.join(root, '.venv') }, root);

    expect(launcher.launch('ruff', []).env).toEqual({
      VIRTUAL_ENV: path.join(root, '.venv'),
      PATH: `${path.join(root, '.venv/bin')}${path.delimiter}`,
    });
  });

  it('says why poetry could not run', () => {
    const root = scratch.directory();

    expect(() =>
      openEnvironment({ kind: 'poetry' }, root, () => ({
        status: null,
        stdout: '',
        stderr: '',
        error: { code: 'EACCES', message: 'permission denied' },
      })),
    ).toThrow(`poetry could not run for ${root}: permission denied`);
  });
});
