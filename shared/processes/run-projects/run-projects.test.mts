import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runProjectsEnvironment, runSelection } from './run-projects.mts';

describe('the selection of a run', () => {
  const at = (root: string, folders: readonly string[]) =>
    runSelection(runProjectsEnvironment(folders.map((folder) => path.join(root, folder))));

  it('is the same wherever the checkout lies and in whatever order it is named', () => {
    const one = at('/one/repo', ['crates/b', 'crates/a', 'tools/c']);

    expect(one).toEqual(['crates/a', 'crates/b', 'tools/c']);
    expect(at('/two', ['tools/c', 'crates/a', 'crates/b'])).toEqual(one);
  });

  it('differs when another project is selected, and is empty outside a run', () => {
    expect(at('/repo', ['crates/a'])).not.toEqual(at('/repo', ['crates/a', 'crates/b']));
    expect(runSelection({})).toEqual([]);
  });
});
