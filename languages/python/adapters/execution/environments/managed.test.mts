import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../../test-support/scratch.mts';
import { detectEnvironment, openEnvironment } from '../../typed/environment/environment-views.mts';
import { installHint } from './install-hints.mts';
import { installFakeManager } from './test-support/fake-installer.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

function write(root: string, relative: string, text = ''): void {
  scratch.write(root, { [relative]: text });
}

function withManager(
  name: string,
  spec: { output?: string; status?: number; error?: string },
): void {
  const tools = scratch.directory();
  installFakeManager(path.join(tools, name), spec);
  scratch.setEnvironment('PATH', `${tools}${path.delimiter}/usr/bin${path.delimiter}/bin`);
}

function withoutManagers() {
  scratch.setEnvironment('PATH', scratch.directory());
}

describe('detecting a pipenv, hatch or conda project', () => {
  it.each([
    ['Pipfile', 'pipenv'],
    ['Pipfile.lock', 'pipenv'],
    ['hatch.toml', 'hatch'],
    ['environment.yml', 'conda'],
    ['environment.yaml', 'conda'],
  ])('detects %s as %s', (file, kind) => {
    const root = scratch.directory();
    write(root, file);

    expect(detectEnvironment(root)).toEqual({ kind, detected: true });
  });

  it('detects hatch from the environments table of pyproject.toml, not from the build backend', () => {
    const root = scratch.directory();
    write(root, 'pyproject.toml', '[tool.hatch.build.targets.wheel]\npackages = ["src/a"]\n');
    expect(detectEnvironment(root)).toEqual({ kind: 'path' });

    write(root, 'pyproject.toml', '[tool.hatch.envs.default]\ndependencies = ["pytest"]\n');
    expect(detectEnvironment(root)).toEqual({ kind: 'hatch', detected: true });

    write(root, 'pyproject.toml', '[tool.hatch.envs.test.scripts]\nrun = "pytest"\n');
    expect(detectEnvironment(root)).toEqual({ kind: 'hatch', detected: true });
  });

  it('puts the lock files of uv and poetry before them and a .venv after them', () => {
    const root = scratch.directory();
    write(root, 'Pipfile');
    write(root, '.venv/bin/python');
    expect(detectEnvironment(root)).toEqual({ kind: 'pipenv', detected: true });

    write(root, 'poetry.lock');
    expect(detectEnvironment(root)).toEqual({ kind: 'poetry' });
  });

  it.each(['pipenv', 'hatch', 'conda'])('lets the setting name %s', (name) => {
    expect(detectEnvironment(scratch.directory(), name)).toEqual({ kind: name });
  });
});

describe('opening a pipenv environment', () => {
  it('uses the virtualenv pipenv reports', () => {
    const root = scratch.directory();
    const venv = scratch.directory();
    write(venv, 'bin/pytest');
    withManager('pipenv', { output: venv });

    const launcher = openEnvironment({ kind: 'pipenv', detected: true }, root);

    expect(launcher.description).toBe('pipenv');
    expect(launcher.launch('pytest', []).command).toBe(path.join(venv, 'bin/pytest'));
  });

  it('reports a Pipfile project without a virtualenv', () => {
    const root = scratch.directory();
    withManager('pipenv', { status: 1, error: 'No virtualenv has been created' });

    expect(() => openEnvironment({ kind: 'pipenv', detected: true }, root)).toThrow(
      `pipenv has no virtualenv for ${root}: run \`pipenv install --dev\` first, or set "python.environment" (No virtualenv has been created)`,
    );
  });

  it('carries on with the PATH when pipenv is not installed and was only detected', () => {
    withoutManagers();

    expect(
      openEnvironment({ kind: 'pipenv', detected: true }, scratch.directory()).description,
    ).toBe('PATH');
  });

  it('fails when pipenv is not installed and the setting asked for it', () => {
    const root = scratch.directory();
    withoutManagers();

    expect(() => openEnvironment({ kind: 'pipenv' }, root)).toThrow(
      `No pipenv environment found for ${root}: install pipenv with \`pipx install pipenv\` or \`pip install pipenv\` or activate the environment, or set "python.environment"`,
    );
  });
});

describe('opening a hatch environment', () => {
  it('uses the environment hatch finds', () => {
    const root = scratch.directory();
    const venv = scratch.directory();
    write(venv, 'bin/ruff');
    withManager('hatch', { output: venv });

    const launcher = openEnvironment({ kind: 'hatch', detected: true }, root);

    expect(launcher.description).toBe('hatch');
    expect(launcher.launch('ruff', []).command).toBe(path.join(venv, 'bin/ruff'));
  });

  it('asks to create an environment hatch has only named', () => {
    const root = scratch.directory();
    const missing = path.join(root, 'nope');
    withManager('hatch', { output: missing });

    expect(() => openEnvironment({ kind: 'hatch', detected: true }, root)).toThrow(
      `hatch has not created its environment at ${missing}: run \`hatch env create\` first, or set "python.environment"`,
    );
  });

  it('carries on with the PATH when hatch is not installed and was only detected', () => {
    withoutManagers();

    expect(
      openEnvironment({ kind: 'hatch', detected: true }, scratch.directory()).description,
    ).toBe('PATH');
  });
});

describe('opening a conda environment', () => {
  it('uses the prefix declared in environment.yml', () => {
    const root = scratch.directory();
    const prefix = scratch.directory();
    write(prefix, 'bin/pytest');
    write(root, 'environment.yml', `name: demo\nprefix: ${prefix}\ndependencies:\n  - pytest\n`);

    const launcher = openEnvironment({ kind: 'conda', detected: true }, root);

    expect(launcher.description).toBe('conda');
    expect(launcher.launch('pytest', ['-q'])).toEqual({
      command: path.join(prefix, 'bin/pytest'),
      args: ['-q'],
      env: { CONDA_PREFIX: prefix },
    });
    expect(launcher.launch('ruff', []).command).toBe('ruff');
    expect(launcher.launch('../outside', []).command).toBe('../outside');
  });

  it('finds an environment by name through conda', () => {
    const root = scratch.directory();
    const prefix = path.join(scratch.directory(), 'demo');
    write(prefix, 'bin/python');
    write(root, 'environment.yml', 'name: demo\n');
    withManager('conda', { output: JSON.stringify({ envs: ['/opt/conda', prefix] }) });

    expect(openEnvironment({ kind: 'conda', detected: true }, root).launch('python', [])).toEqual({
      command: path.join(prefix, 'bin/python'),
      args: [],
      env: { CONDA_PREFIX: prefix },
    });
  });

  it('asks to create the environment when conda does not list it', () => {
    const root = scratch.directory();
    write(root, 'environment.yml', 'name: demo\n');
    withManager('conda', { output: '{"envs": ["/opt/conda"]}' });

    expect(() => openEnvironment({ kind: 'conda', detected: true }, root)).toThrow(
      'conda has no environment named demo: run `conda env create -f environment.yml` first, or set "python.environment"',
    );
  });

  it('carries on with the PATH when conda is not installed', () => {
    const root = scratch.directory();
    write(root, 'environment.yml', 'name: demo\n');
    withoutManagers();

    expect(openEnvironment({ kind: 'conda', detected: true }, root).description).toBe('PATH');
  });

  it('reports a declared prefix that does not exist', () => {
    const root = scratch.directory();
    const prefix = path.join(root, 'gone');
    write(root, 'environment.yml', `prefix: ${prefix}\n`);

    expect(() => openEnvironment({ kind: 'conda', detected: true }, root)).toThrow(
      `No conda environment at ${prefix}: create it with \`conda env create -f environment.yml\`, or set "python.environment"`,
    );
  });
});

type Answer = { status?: number; stdout?: string; stderr?: string; error?: object };

function answering({ status = 0, stdout = '', stderr = '', error }: Answer) {
  return () => ({ status, stdout, stderr, error });
}

describe('a manager that answers badly', () => {
  it.each([
    [
      'pipenv that cannot run',
      'pipenv',
      { error: { code: 'EACCES', message: 'denied' } },
      'pipenv could not run for ROOT: denied',
    ],
    [
      'pipenv that fails without a word',
      'pipenv',
      { status: 1 },
      'pipenv has no virtualenv for ROOT: run `pipenv install --dev` first, or set "python.environment" (no environment reported)',
    ],
    [
      'hatch that fails',
      'hatch',
      { status: 1, stderr: 'no such env' },
      'hatch has no environment for ROOT: run `hatch env create` first, or set "python.environment" (no such env)',
    ],
    [
      'hatch that finds nothing',
      'hatch',
      {},
      'hatch has no environment for ROOT: run `hatch env create` first, or set "python.environment" (no environment reported)',
    ],
  ])('reports %s', (_, kind, answer, message) => {
    const root = scratch.directory();

    expect(() => openEnvironment({ kind }, root, answering(answer))).toThrow(
      message.replace('ROOT', root),
    );
  });

  it('asks to create the conda environment when conda cannot list any', () => {
    const root = scratch.directory();
    write(root, 'environment.yml', 'name: demo\n');

    expect(() => openEnvironment({ kind: 'conda' }, root, answering({ status: 1 }))).toThrow(
      'conda has no environment named demo',
    );
  });

  it.each([
    ['the base environment', 'name: base\n'],
    ['no environment file', undefined],
  ])('carries on with the PATH for a detected conda project that names %s', (_, text) => {
    const root = scratch.directory();
    if (text !== undefined) {
      write(root, 'environment.yml', text);
    }

    expect(openEnvironment({ kind: 'conda', detected: true }, root).description).toBe('PATH');
  });
});

describe('the install hint of an environment kind', () => {
  it('is empty for a kind that has none', () => {
    expect([installHint('pdm'), installHint('venv')]).toEqual([
      'install pdm with `pipx install pdm` or `pip install pdm`',
      '',
    ]);
  });
});
