import { rmSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import {
  ageTree,
  useProjectFixtures,
} from '../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { projectFilePaths } from '../project-files.mts';
import { rootAddsOnlyIgnored } from './root-entries.mts';

const { gitProject } = useProjectFixtures();
const SOURCES = { 'README.md': '', 'src/a.ts': '' };

function relisted(
  before: Readonly<Record<string, string>>,
  replace: (root: string) => void,
): string[] {
  const root = gitProject({ ...SOURCES, ...before });
  ageTree(root);
  projectFilePaths(root);
  rmSync(path.join(root, 'x'), { recursive: true });
  replace(root);
  return projectFilePaths(root);
}

describe('a root entry replaced by another kind of entry with the same name', () => {
  it('lists the files of a folder that took the place of a file', () => {
    const files = relisted({ x: '' }, (root) => {
      writeFiles(root, { 'x/a.ts': '' });
    });

    expect(files).toEqual(['README.md', 'src/a.ts', 'x/a.ts']);
  });

  it('lists a file that took the place of a folder', () => {
    const files = relisted({ 'x/a.ts': '' }, (root) => {
      writeFiles(root, { x: '' });
    });

    expect(files).toEqual(['README.md', 'src/a.ts', 'x']);
  });

  it('no longer lists a file that a link took the place of', () => {
    const files = relisted({ x: '' }, (root) => {
      symlinkSync('README.md', path.join(root, 'x'));
    });

    expect(files).toEqual(['README.md', 'src/a.ts']);
  });

  it('lists a file that took the place of a folder with tracked files', () => {
    const root = gitProject({ ...SOURCES, 'x/a.ts': '' }, { tracked: ['x/a.ts'] });
    ageTree(root);
    projectFilePaths(root);
    rmSync(path.join(root, 'x'), { recursive: true });
    writeFiles(root, { x: '' });

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.ts', 'x']);
  });

  it('lists a file that took the place of a folder with tracked files further down', () => {
    const root = gitProject({ ...SOURCES, 'x/y/a.ts': '' }, { tracked: ['x/y/a.ts'] });
    rmSync(path.join(root, 'x'), { recursive: true });
    writeFiles(root, { x: '' });

    expect(projectFilePaths(root)).toEqual(['README.md', 'src/a.ts', 'x']);
  });

  it('fails instead of leaving out tracked files whose folder cannot be read', () => {
    const root = gitProject({ ...SOURCES, 'x/a.ts': '' }, { tracked: ['x/a.ts'] });
    rmSync(path.join(root, 'x'), { recursive: true });
    symlinkSync('x', path.join(root, 'x'));

    expect(() => projectFilePaths(root)).toThrow('ELOOP');
  });
});

it('keeps the listing when Git wrote a listed link as a plain file', () => {
  const root = gitProject({ ...SOURCES, x: 'README.md' });
  const tree = {
    files: ['README.md', 'src/a.ts', 'x'],
    links: new Set(['x']),
    submodules: new Set<string>(),
    gitPaths: [],
  };

  expect(rootAddsOnlyIgnored(root, { tree, folders: ['.', 'src'] }, () => [])).toBe(true);
});
