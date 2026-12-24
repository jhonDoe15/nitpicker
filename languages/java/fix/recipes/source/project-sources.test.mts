import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { projectSources, projectTexts } from './project-sources.mts';

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function project(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-project-sources-'));
  roots.push(root);
  writeFiles(root, { 'A.java': 'class A {}\n', 'Gone.java': '', 'a.kts': '', 'b.gradle': '' });
  return root;
}

function read(name: string): string | undefined {
  return name === 'Gone.java' || name === 'b.gradle' ? undefined : `// ${name}\n`;
}

describe('the sources of a project', () => {
  it('leave out the files that cannot be read', () => {
    const root = project();
    const { sources, others } = projectSources(root, read);

    expect(sources.map(({ path: name }) => name)).toEqual(['A.java']);
    expect(others.map(({ path: name }) => name)).toEqual(['a.kts']);
    expect(
      projectTexts(root, read)
        .map(({ path: name }) => name)
        .toSorted((left, right) => left.localeCompare(right)),
    ).toEqual(['A.java', 'a.kts']);
  });
});
