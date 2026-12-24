import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import { cargoCrates, cargoManifests, parsedToml } from './cargo-crates.mts';
import type { ManifestEntry, TomlTable } from './cargo-crates.mts';

const project = useTempProjects('nitpicker-cargo-');

function entry(folder: string, manifest: TomlTable): ManifestEntry {
  return { file: `${folder}/Cargo.toml`, folder, manifest };
}

const named = (folder: string, extra: TomlTable = {}) =>
  entry(folder, { package: { name: folder }, ...extra });

describe('cargo manifests', () => {
  it('skips a manifest that is missing or not TOML', () => {
    const root = project({ 'a/Cargo.toml': '[package\n', 'b/Cargo.toml': '[package]\n' });

    expect(parsedToml(root, 'c/Cargo.toml')).toBeUndefined();
    expect(
      cargoManifests(root, ['a/Cargo.toml', 'b/Cargo.toml', 'src/main.rs']).map(
        ({ folder }) => folder,
      ),
    ).toEqual(['b']);
  });
});

describe('cargo crates', () => {
  it('finds the binaries under src/bin and leaves other files', () => {
    const files = [
      'src/bin/one.rs',
      'src/bin/two/main.rs',
      'src/bin/two/helper.rs',
      'src/bin/notes.md',
      'bin/three.rs',
      'tools/bin/four.rs',
      'tools/src/bin/five.rs',
    ];
    const crates = cargoCrates([named('.'), named('tools')], files);

    expect(crates.map(({ roots }) => roots)).toEqual([
      ['src/bin/one.rs', 'src/bin/two/main.rs'],
      ['tools/src/bin/five.rs'],
    ]);
  });

  it('inherits from the nearest workspace, under the renamed crate', () => {
    const inherit = { dependencies: { pool: { workspace: true } } };
    const workspace = (folder: string, target: string) =>
      entry(folder, { workspace: { dependencies: { pool: { package: target } } } });
    const crates = cargoCrates(
      [
        workspace('nested', 'rayon'),
        workspace('.', 'serde'),
        named('nested/app', inherit),
        named('app', inherit),
      ],
      [],
    );

    expect(crates.map(({ folder, threadPool }) => [folder, threadPool])).toEqual([
      ['nested/app', true],
      ['app', false],
    ]);
  });

  it('counts the renamed crate and only targets that build for Linux', () => {
    const rayon = { dependencies: { pool: { package: 'rayon' } } };
    const crates = cargoCrates(
      [
        named('renamed', rayon),
        named('linux', { target: { 'cfg(unix)': rayon } }),
        named('other', { target: { 'cfg(not(target_os = "linux"))': rayon } }),
      ],
      [],
    );

    expect(crates.map(({ threadPool }) => threadPool)).toEqual([true, true, false]);
  });
});
