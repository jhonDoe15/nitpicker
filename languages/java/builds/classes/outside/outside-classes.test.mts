import path from 'node:path';
import { expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { comesFromOutside } from './outside-classes.mts';

const projectWith = useTempProjects('nitpicker-outside-classes-');
const CLASSES = ['own.A', 'own.A$B', 'far.C', 'far.C$D', 'far.Made', 'own.E', 'Top'];

function leftOut(outside: readonly string[]): string[] {
  const root = projectWith({
    'in/own/A.java': '',
    'out/far/C.java': '',
    'out/own/A.java': '',
    'out/own/E.java': '',
    'out/readme.txt': '',
  });
  const isLeftOut = comesFromOutside({
    sourceRoots: [path.join(root, 'in')],
    outsideFolders: outside.map((folder) => path.join(root, folder)),
  });
  return CLASSES.filter((name) => isLeftOut(name));
}

it('leaves out the classes and packages that only an outside source folder declares', () => {
  expect(leftOut(['out'])).toEqual(['far.C', 'far.C$D', 'far.Made', 'own.E']);
});

it('leaves out nothing without an outside source folder', () => {
  expect([leftOut([]), leftOut(['missing'])]).toEqual([[], []]);
  expect(comesFromOutside(undefined)('far.C')).toBe(false);
});
