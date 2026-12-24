import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { pythonOutsideRootsNotices } from './outside-roots-notice.mts';
import { pythonNotices } from './python-notices.mts';

const project = {
  projectRoot: '/missing',
  sourceRoots: ['src'],
  isTestFile: (file: string) => file.startsWith('tests/') || file.endsWith('_test.py'),
};

describe('pythonOutsideRootsNotices', () => {
  it('names changed Python files outside the source roots', () => {
    const notice = pythonOutsideRootsNotices(['src/app/a.py', 'tools/b.py', 'lib/c.pyi'], project);

    expect(notice).toEqual([
      '2 changed Python files are outside python.sourceRoots, so only the lint and format checks see them: ' +
        'lib/c.pyi, tools/b.py. Move them under a source root or add their folders to python.sourceRoots; ' +
        'to leave them unchecked, list them in "exclude" in nitpicker.config.json.',
    ]);
  });

  it('takes the project as the root when the source root is .', () => {
    expect(pythonOutsideRootsNotices(['tools/b.py'], { ...project, sourceRoots: ['.'] })).toEqual(
      [],
    );
  });

  it('stays quiet for tests, tool files, documentation, installed and hidden folders, exclusions and generated code', () => {
    const files = [
      'tests/test_a.py',
      'scripts/x_test.py',
      'conftest.py',
      'setup.py',
      'noxfile.py',
      'docs/conf.py',
      'examples/demo.py',
      'venv/lib/x.py',
      'build/lib/x.py',
      '.tox/x.py',
      'vendor/y.py',
      'api/schema_pb2.py',
      'README.md',
    ];

    expect(pythonOutsideRootsNotices(files, { ...project, exclude: ['vendor/**'] })).toEqual([]);
  });
});

describe('pythonNotices', () => {
  it('reads the declared source roots and exclusions of the config', () => {
    const notices = pythonNotices(
      { preset: 'python', python: { sourceRoots: ['lib'] } },
      { exclude: ['vendor/**'] },
      mkdtempSync(path.join(tmpdir(), 'nitpicker-python-notices-')),
    );

    expect(notices(['lib/a.py', 'tools/b.py', 'vendor/c.py'])).toEqual([
      '1 changed Python file is outside python.sourceRoots, so only the lint and format checks see it: ' +
        'tools/b.py. Move it under a source root or add its folder to python.sourceRoots; ' +
        'to leave it unchecked, list it in "exclude" in nitpicker.config.json.',
    ]);
  });
  it('takes the source roots of the layout when the config declares none', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-python-notices-'));
    mkdirSync(path.join(root, 'src/app'), { recursive: true });
    writeFileSync(path.join(root, 'src/app/__init__.py'), '');
    const notices = pythonNotices({ preset: 'python' }, {}, root);

    expect(notices(['src/app/a.py', 'tools/b.py'])).toEqual([
      '1 changed Python file is outside python.sourceRoots, so only the lint and format checks see it: ' +
        'tools/b.py. Move it under a source root or add its folder to python.sourceRoots; ' +
        'to leave it unchecked, list it in "exclude" in nitpicker.config.json.',
    ]);
  });
});
