import { afterEach, describe, expect, it } from 'vitest';
import { createScratch } from '../../test-support/scratch.mts';
import { isOwnModulePattern, mypyOwnModules } from '../mypy-layers.mts';
import { parseToml } from '../project-tool-layers.mts';

const scratch = createScratch();

afterEach(scratch.cleanup);

describe('the modules mypy counts as the project own', () => {
  it('are the packages and files of the source roots and mypy_path, hidden folders aside', () => {
    const projectRoot = scratch.write(scratch.directory(), {
      'src/shop/a.py': '',
      'src/tool.pyi': '',
      'src/notes.txt': '',
      'src/.cache/a.py': '',
      'typed/requests-stubs/api.pyi': '',
    });

    expect(
      mypyOwnModules(
        { projectRoot, project: { sourceRoots: ['src'] } },
        { options: { mypy_path: '$MYPY_CONFIG_FILE_DIR/typed:missing' } },
      ),
    ).toEqual(new Set(['shop', 'tool', 'requests']));
  });

  it.each([
    ['*', true],
    ['shop.models', true],
    ['requests', false],
  ])('match the module pattern %s: %s', (pattern, own) => {
    expect(isOwnModulePattern(pattern, new Set(['shop']))).toBe(own);
  });
});

describe('a TOML config of a project tool', () => {
  it('is read as its root table', () => {
    expect(parseToml('[tool.ruff]\nline-length = 90\n')).toEqual({
      tool: { ruff: { 'line-length': 90 } },
    });
  });
});
