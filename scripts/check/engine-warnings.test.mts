import { describe, expect, it, vi } from 'vitest';
import { type CargoRunner, buildsTheEngine, engineWarningsExitCode } from './engine-warnings.mts';

describe('the check for compiler warnings in the engine', () => {
  it.each([
    'engine/src/main.rs',
    'engine/tests/cli.rs',
    'engine/Cargo.toml',
    'engine/Cargo.lock',
    'engine/rust-toolchain.toml',
  ])('runs for %s', (file) => {
    expect(buildsTheEngine(file)).toBe(true);
  });

  it.each([
    'engine/README.md',
    'engine/tests/fixtures/rust/rules/sample.rs',
    'languages/rust/adapters/fixtures/a.rs',
    'core/cli.mts',
  ])('does not run for %s', (file) => {
    expect(buildsTheEngine(file)).toBe(false);
  });

  it('builds the tests and programs with every warning as an error', () => {
    const cargo = vi.fn<CargoRunner['cargo']>(() => ({ passed: true }));
    const write = vi.fn<(text: string) => void>();

    expect(
      engineWarningsExitCode(
        { PATH: '/bin', RUSTFLAGS: '-A unused' },
        { cargo, stderr: { write } },
      ),
    ).toBe(0);
    expect(cargo).toHaveBeenCalledExactlyOnceWith(['check', '--locked', '--tests', '--bins'], {
      PATH: '/bin',
      RUSTFLAGS: '-D warnings',
    });
    expect(write).not.toHaveBeenCalled();
  });

  it.each([
    [{ passed: false }, 'fix what cargo reports above'],
    [{ passed: false, startProblem: 'spawnSync cargo ENOENT' }, 'spawnSync cargo ENOENT'],
  ])('fails when cargo ends with %o', (result, reason) => {
    const write = vi.fn<(text: string) => void>();

    expect(engineWarningsExitCode({}, { cargo: () => result, stderr: { write } })).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith(`engine warnings check failed: ${reason}\n`);
  });
});
