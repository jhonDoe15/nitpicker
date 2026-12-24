import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { builtCrates, muslBuilds } from './cargo-builds.mts';
import type { MuslBuild } from './cargo-builds.mts';
import { cargoCrates } from './cargo-crates.mts';
import type { ManifestEntry, TomlTable } from './cargo-crates.mts';

const project = useTempProjects('nitpicker-builds-');
const TARGET = '--target x86_64-unknown-linux-musl';

describe('musl builds', () => {
  it('reads the folder of a cd and of a manifest path', () => {
    const script = `cd app && cargo build ${TARGET}\ncargo build ${TARGET} --manifest-path tools/cli/Cargo.toml\n`;
    const root = project({ 'ci/build.sh': script });

    expect(
      muslBuilds(root, ['ci/build.sh']).map(({ directory, manifests }) => [directory, manifests]),
    ).toEqual([
      ['ci/app', []],
      ['ci', ['ci/tools/cli']],
    ]);
  });

  it('reads nothing from a listed build file that is missing', () => {
    expect(muslBuilds(project({}), ['Makefile'])).toEqual([]);
  });
});

describe('built crates', () => {
  const entry = (folder: string, manifest: TomlTable): ManifestEntry => ({
    file: `${folder}/Cargo.toml`,
    folder,
    manifest,
  });
  const manifests = [
    entry('.', { workspace: { members: ['a', 'b'], 'default-members': ['a'] } }),
    entry('a', { package: { name: 'a' } }),
    entry('b', { package: { name: 'b' } }),
  ];
  const crates = cargoCrates(manifests, []);

  function built(build: Partial<MuslBuild>, known = manifests): string[] {
    const whole = { file: 'Makefile', directory: '.', names: [], manifests: [] };
    return builtCrates({ ...whole, wholeWorkspace: false, ...build }, known, crates).map(
      ({ name }) => name,
    );
  }

  it('builds the default members, or every member of the whole workspace', () => {
    expect(built({})).toEqual(['a']);
    expect(built({ wholeWorkspace: true })).toEqual(['a', 'b']);
  });

  it('builds the crates of the manifests a command names', () => {
    expect(built({ manifests: ['b'] })).toEqual(['b']);
  });

  it('builds nothing from a folder with no manifest above it', () => {
    expect(built({ directory: 'c/d' }, [])).toEqual([]);
  });
});
