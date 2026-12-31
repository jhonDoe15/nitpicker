import { mkdirSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { undeclaredProjects } from './detect.mts';
import { listRepositoryFiles } from './repository-files.mts';

const git = useGitFixtures();

const CRATE = '[package]\nname = "inner"\nversion = "0.1.0"\n';
const MODULE = 'module example.com/inner\n';

function found(files: Record<string, string>, exclude: string[] = []): string[] {
  const { root } = git.createGitRepository(files, { prefix: 'nitpicker-nested-' });
  return undeclaredProjects({
    root,
    files: listRepositoryFiles(root),
    projects: [],
    exclude,
  }).map(({ path, origin }) => `${path} (${origin})`);
}

describe('nested Rust and Go projects', () => {
  it('counts a Cargo.toml with a package or workspace table', () => {
    expect(
      found({
        'a/Cargo.toml': CRATE,
        'b/Cargo.toml': '[workspace]\nmembers = []\n',
        'c/go.mod': MODULE,
      }),
    ).toEqual(['a (Rust project)', 'b (Rust project)', 'c (Go module)']);
  });

  it('leaves out a Cargo.toml that is broken or declares neither, but not the crate below it', () => {
    expect(
      found({
        'broken/Cargo.toml': '[package',
        'broken/inner/Cargo.toml': CRATE,
        'settings/Cargo.toml': '[profile.release]\nlto = true\n',
        'scalar/Cargo.toml': 'package = "x"\n',
      }),
    ).toEqual(['broken/inner (Rust project)']);
  });

  it('keeps the root, skipped and excluded folders and inner projects out', () => {
    expect(
      found(
        {
          'Cargo.toml': CRATE,
          'go.mod': MODULE,
          'crate/Cargo.toml': CRATE,
          'crate/inner/Cargo.toml': CRATE,
          'svc/go.mod': MODULE,
          'svc/tools/go.mod': MODULE,
          'vendor/dep/go.mod': MODULE,
          'target/package/Cargo.toml': CRATE,
          'tests/fixtures/x/Cargo.toml': CRATE,
          'testdata/x/go.mod': MODULE,
          'generated/client/Cargo.toml': CRATE,
        },
        ['generated/**'],
      ),
    ).toEqual(['crate (Rust project)', 'svc (Go module)']);
  });

  it('names a folder once when it is a script package and a crate', () => {
    expect(
      found({
        'addon/package.json': '{"name":"addon"}',
        'addon/src/index.ts': 'export {};\n',
        'addon/Cargo.toml': CRATE,
      }),
    ).toEqual(['addon (TypeScript package)']);
  });

  it('labels a folder with both go.mod and Cargo.toml as a Go module to match preset order', () => {
    expect(
      found({
        'both/go.mod': MODULE,
        'both/Cargo.toml': CRATE,
      }),
    ).toEqual(['both (Go module)']);
  });

  it('ignores a Cargo.toml symlink that points at a directory', () => {
    const { root } = git.createGitRepository(
      { 'target-dir/keep': '', 'tests/fixtures/x/keep': '', 'broken/keep': '' },
      { prefix: 'nitpicker-symlink-cargo-' },
    );
    mkdirSync(path.join(root, 'dir'));
    symlinkSync(path.join(root, 'dir'), path.join(root, 'tests/fixtures/x/Cargo.toml'));
    symlinkSync(path.join(root, 'dir'), path.join(root, 'broken/Cargo.toml'));

    expect(
      undeclaredProjects({
        root,
        files: listRepositoryFiles(root),
        projects: [],
      }),
    ).toEqual([]);
  });
});
