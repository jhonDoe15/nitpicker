import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { readJavaFileLimitFindings } from './java-structure.mts';

const projectWith = useTempProjects('nitpicker-structure-roots-');

function sevenClasses(folder: string): [string, string][] {
  return ['A', 'B', 'C', 'D', 'E', 'F', 'G'].map((name) => [
    `${folder}/${name}.java`,
    `class ${name} {}\n`,
  ]);
}

describe('file limits of a source root that is the project folder', () => {
  it.each(['', '.'])('count "%s" without its build and test folders', (root) => {
    const project = projectWith(
      Object.fromEntries(['build/generated/src', 'demo', 'tests/demo'].flatMap(sevenClasses)),
    );
    const found = readJavaFileLimitFindings(project, {
      manifest: { sourceRoots: [root], testSourceRoots: ['tests'] },
      kotlin: false,
    });
    expect(found.map(({ path }) => path)).toEqual(['demo', 'tests/demo']);
  });
});
