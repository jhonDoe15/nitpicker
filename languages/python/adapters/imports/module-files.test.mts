import { describe, expect, it } from 'vitest';
import { createModuleFiles } from './module-files.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

function moduleFiles() {
  const root = temporaryRoot('nitpicker-python-module-files-');
  writeFiles(root, {
    'plain/__init__.py': '',
    'plain/aliasing.py': 'sys.modules["plain.aliasing.extra"] = extra\n',
    'spread/__init__.py': '__path__ = extend_path(__path__, __name__)\n',
  });
  return createModuleFiles(root);
}

describe('the parts of a dotted import that the folders lack', () => {
  it.each<[string, string, readonly string[], number]>([
    ['the index of the first missing part', '.', ['plain', 'gone'], 1],
    ['nothing below a package that rewires its path', '.', ['spread', 'gone'], -1],
    ['nothing below a module that registers submodules', '.', ['plain', 'aliasing', 'x'], -1],
    ['nothing from a folder outside the project', '..', ['gone'], -1],
  ])('are %s', (_, start, parts, missing) => {
    expect(moduleFiles().missingPart(start, parts)).toBe(missing);
  });

  it('finds no module, package or rewiring outside the project', () => {
    const files = moduleFiles();

    expect(files.hasModule('..', 'plain')).toBe(false);
    expect(files.isRegularPackage('..')).toBe(false);
    expect(files.rewires('../x.py')).toBe(false);
  });
});
