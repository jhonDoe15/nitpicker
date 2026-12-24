import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../../test-support/scratch.mts';
import { pyrightConfigLabel, readProjectPyright } from './pyright-project-config.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

const project = (files: Readonly<Record<string, string>>) =>
  scratch.write(scratch.directory(), files);

describe('reading the pyright config of a project', () => {
  it('follows extends into a plain TOML file and makes its paths absolute', () => {
    const root = project({
      'pyrightconfig.json': '{"extends":"base/shared.toml","include":["src",1]}',
      'base/shared.toml': 'venv = "env"\nexecutionEnvironments = [{ reportAny = false }]\n',
    });
    const base = path.join(root, 'base');

    expect(readProjectPyright(root, 'pyright')).toEqual({
      file: path.join(root, 'pyrightconfig.json'),
      files: [path.join(root, 'pyrightconfig.json'), path.join(base, 'shared.toml')],
      table: undefined,
      config: {
        venv: 'env',
        venvPath: base,
        executionEnvironments: [{ reportAny: false, root: base }],
        include: [path.join(root, 'src'), 1],
      },
    });
  });

  it('stops at an extended pyproject.toml without a pyright table', () => {
    const root = project({
      'pyrightconfig.json': '{"extends":"base/pyproject.toml","strict":["a"]}',
      'base/pyproject.toml': '[project]\nname = "base"\n',
    });

    expect(readProjectPyright(root, 'pyright')).toEqual({
      file: path.join(root, 'pyrightconfig.json'),
      files: [path.join(root, 'pyrightconfig.json'), path.join(root, 'base/pyproject.toml')],
      table: undefined,
      config: { strict: [path.join(root, 'a')] },
    });
  });

  it('reads no table of pyproject.toml for a checker that has none', () => {
    const root = project({ 'pyproject.toml': '[tool.pyright]\nstrict = []\n' });

    expect(readProjectPyright(root, 'mypy')).toBeUndefined();
  });
});

describe('the label of the pyright config', () => {
  it.each([
    [undefined, 'config/pyrightconfig.json'],
    ['[tool.pyright]', '[tool.pyright] in config/pyrightconfig.json'],
  ])('names the table %s and the file relative to the project', (table, label) => {
    const file = path.join('/project', 'config', 'pyrightconfig.json');

    expect(pyrightConfigLabel({ file, files: [file], table }, '/project')).toBe(label);
  });
});
