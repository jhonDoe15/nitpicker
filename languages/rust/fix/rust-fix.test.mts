import { describe, expect, it } from 'vitest';
import { editionOf } from './rust-fix.mts';

const workspace = {
  workspaceRoot: '/work',
  packages: [
    { name: 'app', manifestPath: '/work/Cargo.toml', edition: '2021', targets: [] },
    { name: 'core', manifestPath: '/work/crates/core/Cargo.toml', edition: '2024', targets: [] },
  ],
};

describe('editionOf', () => {
  it('takes the edition of the package whose folder holds the file most closely', () => {
    expect(editionOf(workspace, '/work/crates/core/src/lib.rs')).toBe('2024');
    expect(editionOf(workspace, '/work/src/main.rs')).toBe('2021');
  });

  it('falls back to the 2015 edition for a file outside every package', () => {
    expect(editionOf(workspace, '/elsewhere/lib.rs')).toBe('2015');
  });
});
