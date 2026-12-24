import path from 'node:path';
import { expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { javaFiles } from './java-files.mts';

const projectWith = useTempProjects('nitpicker-java-files-');

it('lists the Java files of folders and of single files, sorted', () => {
  const root = projectWith({ 'Main.java': '', 'Tool.kt': '', 'demo/A.java': '', 'demo/a.txt': '' });
  const roots = ['demo', 'Tool.kt', 'Main.java'].map((name) => path.join(root, name));
  expect(javaFiles(roots).map((file) => path.relative(root, file))).toEqual([
    'Main.java',
    path.join('demo', 'A.java'),
  ]);
});
