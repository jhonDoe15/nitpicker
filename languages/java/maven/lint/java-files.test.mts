import path from 'node:path';
import { beforeAll, expect, it } from 'vitest';
import {
  copyGitTemplate,
  createGitTemplate,
} from '../../../../core/diff/git/test-support/git-repository.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { javaFiles, sourceFiles } from './java-files.mts';

let template: string;
beforeAll(() => {
  template = createGitTemplate();
});
const projectWith = useTempProjects('nitpicker-java-files-');

it('lists the Java files of folders and of single files, sorted', () => {
  const root = projectWith({ 'Main.java': '', 'Tool.kt': '', 'demo/A.java': '', 'demo/a.txt': '' });
  const roots = ['demo', 'Tool.kt', 'Main.java'].map((name) => path.join(root, name));
  expect(javaFiles(roots).map((file) => path.relative(root, file))).toEqual([
    'Main.java',
    path.join('demo', 'A.java'),
  ]);
});

it('lists generated code that git ignores only when it is asked for', () => {
  const root = projectWith({
    '.gitignore': 'build\n',
    'src/A.java': '',
    'build/generated/B.java': '',
  });
  copyGitTemplate(template, root);
  const module = { basedir: root, buildDirectory: path.join(root, 'build') };
  const roots = ['src', 'build/generated'].map((name) => path.join(root, name));
  const listed = (configs: unknown) =>
    sourceFiles(module, roots, configs).map((file) => path.basename(file));

  expect(listed({})).toEqual(['A.java']);
  expect(listed({ generated: { analyze: true } })).toEqual(['B.java', 'A.java']);
});
