import { describe, expect, it } from 'vitest';
import { declaredNames, topPackage } from './import-names.mts';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

describe('the names a project declares', () => {
  it('leaves out the build requirements of a pyproject.toml that does not parse', () => {
    const root = temporaryRoot('nitpicker-python-import-names-');
    writeFiles(root, { 'pyproject.toml': '[build-system\n' });
    const dependency = {
      name: 'Rich',
      normalized: 'rich',
      group: 'production',
      file: 'r.txt',
      versions: '',
    };

    expect(declaredNames(root, { manifest: 'r.txt', dependencies: [dependency] })).toEqual(
      new Set(['rich']),
    );
  });

  it.each([
    ['os.path.join', 'os'],
    ['os', 'os'],
    ['', ''],
  ])('takes the top package of %j', (dotted, top) => {
    expect(topPackage(dotted)).toBe(top);
  });
});
