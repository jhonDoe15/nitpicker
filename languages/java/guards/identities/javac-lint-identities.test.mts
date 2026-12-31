import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readLintFindings } from '../javac-lint.mts';
import { createGuardProjects, javaClass, newLines } from '../test-support/guard-project.mts';

const guardProjects = createGuardProjects();

describe('javac identities', () => {
  afterEach(() => {
    guardProjects.remove();
  });

  const MAPS = javaClass('class A {', ['java.util.Map first;', 'java.util.Map second;']);
  const MAPS_ADDED = javaClass('class A {', [
    'java.util.Map added;',
    'java.util.Map first;',
    'java.util.Map second;',
  ]);

  function lintFindings(files: Record<string, string>): ReturnType<typeof readLintFindings> {
    const root = guardProjects.project(files);
    return readLintFindings(path.join(root, 'reports'), { projectRoot: root });
  }

  function rawMap(file: string, lines: number[]): string[] {
    return lines.map((line) => `${file}:${String(line)}: warning: [rawtypes] found raw type: Map`);
  }

  it('keeps the javac warnings of a file moved to another package', () => {
    const base = lintFindings({
      'src/main/java/demo/A.java': MAPS,
      'reports/javac-lint.txt': rawMap('src/main/java/demo/A.java', [3, 4]).join('\n'),
    });
    const head = lintFindings({
      'src/main/java/moved/A.java': MAPS.replace('package demo;', 'package moved;'),
      'reports/javac-lint.txt': rawMap('src/main/java/moved/A.java', [3, 4]).join('\n'),
    });

    expect(
      newLines(base, head, new Map([['src/main/java/demo/A.java', 'src/main/java/moved/A.java']])),
    ).toEqual([]);
  });

  it('reports the javac warning of an added line, not of a legacy line with the same message', () => {
    const base = lintFindings({
      'src/main/java/demo/A.java': MAPS,
      'reports/javac-lint.txt': rawMap('src/main/java/demo/A.java', [3, 4]).join('\n'),
    });
    const head = lintFindings({
      'src/main/java/demo/A.java': MAPS_ADDED,
      'reports/javac-lint.txt': rawMap('src/main/java/demo/A.java', [3, 4, 5]).join('\n'),
    });

    expect(newLines(base, head)).toEqual([['src/main/java/demo/A.java', 3]]);
  });
});
