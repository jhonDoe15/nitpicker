import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { collectImports, readImportsReport } from '../python-coupling.mts';
import { readCouplingFindings } from './coupling-views.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';

const { temporaryRoot } = useGitFixtures();

function directory(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-python-coupling-views-');
  writeFiles(root, files);
  return root;
}

const importing = (module: string, name: string) => [{ level: 0, module, names: [name] }];

describe('a malformed import report', () => {
  it('rejects a scan that answers with something other than imports by file', () => {
    const projectRoot = directory({ 'src/app/a.py': '' });
    const context = { projectRoot, reportRoot: directory({}), project: { sourceRoots: ['src'] } };

    expect(() => {
      collectImports(context, () => ({ stdout: '{"src/app/a.py":1}' }));
    }).toThrow(new TypeError('The import scan report is malformed'));
  });

  it('rejects a stored report without its modules', () => {
    const reportRoot = directory({ 'imports.json': '{"imports":{}}' });

    expect(() => {
      readImportsReport(reportRoot);
    }).toThrow(new TypeError('The imports report is malformed'));
  });
});

describe('the file a package finding is put on', () => {
  it('is the __init__.py even when another source root holds an earlier file of the package', () => {
    const modules = [
      { module: 'base.alpha', file: 'a/base/alpha.py', isPackage: false },
      { module: 'base', file: 'b/base/__init__.py', isPackage: true },
      { module: 'feature.a', file: 'feature/a.py', isPackage: false },
      { module: 'feature.b', file: 'feature/b.py', isPackage: false },
      { module: 'other.o', file: 'other/o.py', isPackage: false },
    ];
    const imports = {
      'feature/a.py': importing('base', 'alpha'),
      'feature/b.py': importing('base', 'alpha'),
      'a/base/alpha.py': importing('other', 'o'),
      'other/o.py': importing('feature', 'a'),
    };
    const reportRoot = temporaryRoot('nitpicker-python-coupling-views-');
    writeFileSync(path.join(reportRoot, 'imports.json'), JSON.stringify({ modules, imports }));

    expect(
      readCouplingFindings(reportRoot)
        .filter(({ rule }) => rule === 'stability-direction')
        .map(({ path: file, identity }) => [file, identity]),
    ).toEqual([['b/base/__init__.py', 'package-edge:base->other']]);
  });
});
