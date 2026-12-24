import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../diff/git/test-support/git-repository.mts';
import { projectNames } from '../../project-names.mts';
import { dependencyGraph } from '../graph.mts';

const git = useGitFixtures();

function layout(files: Record<string, string>): string {
  const root = git.temporaryRoot('nitpicker-cargo-graph-');
  writeFiles(root, files);
  return root;
}

const FILES = {
  'Cargo.toml':
    '[workspace]\nmembers = ["crates/*"]\n[workspace.dependencies]\ncore = { path = "crates/core" }\n',
  'crates/core/Cargo.toml': '[package]\nname = "core"\n',
  'crates/api/Cargo.toml':
    '[package]\nname = "api"\n[dependencies]\ncore.workspace = true\nserde = "1"\n',
  'crates/cli/Cargo.toml':
    '[package]\nname = "cli"\n[dependencies]\napi = { path = "../api" }\ncore = "1"\n',
};

describe('Cargo dependencies', () => {
  it('follow path dependencies, also those inherited from the workspace', () => {
    const graph = dependencyGraph(layout(FILES), ['crates/core', 'crates/api', 'crates/cli']);

    expect([...graph].map(([project, needs]) => [project, [...needs]])).toEqual([
      ['crates/core', []],
      ['crates/api', ['crates/core']],
      ['crates/cli', ['crates/api']],
    ]);
  });

  it('are none for a virtual manifest, which names no package', () => {
    const root = layout(FILES);

    expect([...(dependencyGraph(root, ['.', 'crates/core']).get('.') ?? [])]).toEqual([]);
    expect(projectNames(root)).toEqual([]);
  });

  it('name the package', () => {
    expect(projectNames(`${layout(FILES)}/crates/api`)).toEqual(['api']);
  });
});
