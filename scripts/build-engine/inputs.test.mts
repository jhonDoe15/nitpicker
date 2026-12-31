import { mkdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { engineInputPatterns } from '../ci/engine-key/inputs.mts';
import { engineBuildEnvironment, engineKey } from './inputs.mts';

const project = useTempProjects('engine-inputs-');
const COMPILER = 'rustc test';
const files = {
  '.github/actions/engine/action.yml':
    "runs:\n  steps:\n    - env:\n        SOURCES: hashFiles('engine/src/**', 'shared/library-behaviours/**/*.json')\n",
  'engine/src/main.rs': 'engine',
  'shared/library-behaviours/example.json': '{}',
};

describe('local engine cache inputs', () => {
  it('shares a key across checkout paths, timestamps and unrelated edits', () => {
    const first = project(files);
    const second = project({ ...files, 'unrelated.mts': 'unrelated' });
    utimesSync(path.join(second, 'engine/src/main.rs'), 1, 1);
    expect(engineKey(first, {}, COMPILER)).toBe(engineKey(second, {}, COMPILER));
  });

  it.each(['engine/src/main.rs', 'shared/library-behaviours/example.json'])(
    'invalidates a changed embedded or source file: %s',
    (file) => {
      const root = project(files);
      const original = engineKey(root, {}, COMPILER);
      writeFileSync(path.join(root, file), 'changed');
      expect(engineKey(root, {}, COMPILER)).not.toBe(original);
    },
  );

  it('includes added files and removed files, including untracked sources', () => {
    const root = project(files);
    const original = engineKey(root, {}, COMPILER);
    writeFileSync(path.join(root, 'engine/src/new.rs'), 'new');
    expect(engineKey(root, {}, COMPILER)).not.toBe(original);
    rmSync(path.join(root, 'engine/src/new.rs'));
    expect(engineKey(root, {}, COMPILER)).toBe(original);
    rmSync(path.join(root, 'engine/src/main.rs'));
    expect(engineKey(root, {}, COMPILER)).not.toBe(original);
  });

  it('invalidates compiler identities and build flags, but ignores unrelated environment', () => {
    const root = project(files);
    const original = engineKey(root, {}, COMPILER);
    expect(engineKey(root, {}, 'another compiler')).not.toBe(original);
    expect(engineKey(root, { RUSTFLAGS: '-D warnings' }, COMPILER)).not.toBe(original);
    expect(engineKey(root, { CARGO_PROFILE_RELEASE_OPT_LEVEL: '1' }, COMPILER)).not.toBe(original);
    expect(
      engineKey(
        root,
        {
          PWD: '/different',
          SHLVL: '4',
          RUST_LOG: 'info',
          RUST_BACKTRACE: '1',
          CARGO_BUILD_JOBS: '2',
          CARGO_TERM_COLOR: 'always',
          CARGO_TARGET_DIR: '/worktree/target',
          CARGO_BUILD_TARGET_DIR: '/other/target',
          CARGO_BUILD_TARGET: 'overridden-by-host-target',
        },
        COMPILER,
      ),
    ).toBe(original);
    expect(engineKey(root, { CARGO_PROFILE_RELEASE_LTO: 'fat' }, COMPILER)).toBe(original);
    expect(engineBuildEnvironment({ RUSTFLAGS: '-D warnings' })).toEqual({
      RUSTFLAGS: '-D warnings',
      CARGO_PROFILE_RELEASE_LTO: 'false',
      CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16',
    });
  });

  it.each(['.cargo/config.toml', 'engine/.cargo/config', 'engine/build.rs'])(
    'invalidates configuration and build-script changes: %s',
    (file) => {
      const root = project(files);
      const original = engineKey(root, {}, COMPILER);
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), 'changed');
      expect(engineKey(root, {}, COMPILER)).not.toBe(original);
    },
  );

  it('includes Cargo home configuration', () => {
    const root = project(files);
    const cargoHome = project({ 'config.toml': 'original' });
    const environment = { CARGO_HOME: cargoHome };
    const original = engineKey(root, environment, COMPILER);
    writeFileSync(path.join(cargoHome, 'config.toml'), 'changed');
    expect(engineKey(root, environment, COMPILER)).not.toBe(original);
  });

  it('refuses an input pattern that leaves the checkout', () => {
    const outer = project({
      'outside.rs': 'outside',
      'checkout/.github/actions/engine/action.yml':
        "runs:\n  steps:\n    - env:\n        SOURCES: hashFiles('../outside.rs')\n",
    });
    expect(() => engineKey(path.join(outer, 'checkout'), {}, COMPILER)).toThrow('is outside');
  });

  it('refuses missing or empty CI input definitions', () => {
    const root = project({ '.github/actions/engine/action.yml': 'runs: {}' });
    expect(() => engineInputPatterns(root)).toThrow('must be text');
    writeFileSync(
      path.join(root, '.github/actions/engine/action.yml'),
      'runs:\n  steps:\n    - env:\n        SOURCES: hashFiles()\n',
    );
    expect(() => engineInputPatterns(root)).toThrow('empty');
  });
});
