import { existsSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../core/diff/git/test-support/git-repository.mts';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { setup } from './global-setup.mts';

const project = useTempProjects('engine-setup-');
const fixtures = useGitFixtures();
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllEnvs();
});

describe('optional engine test restoration', () => {
  it('warns and continues outside a Git checkout without compiling', () => {
    const root = project({ 'engine/src/main.rs': 'source' });
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    const report = setup({ config: { root } });
    expect(stderr.mock.calls.some(([text]) => String(text).includes('cache unavailable'))).toBe(
      true,
    );
    stderr.mockClear();
    report();
    expect(stderr.mock.calls.some(([text]) => String(text).includes('npm run build:engine'))).toBe(
      true,
    );
    expect(existsSync(path.join(root, 'engine/target'))).toBe(false);
  });

  it('leaves a cache miss to the existing warning without starting a build', () => {
    const { root } = fixtures.createGitRepository({ 'engine/src/main.rs': 'source' });
    vi.stubEnv('NITPICKER_ENGINE', '');
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    setup({ config: { root } });
    const name = process.platform === 'win32' ? 'nitpicker-engine.exe' : 'nitpicker-engine';
    const bin = path.join('engine', 'bin', `${process.platform}-${process.arch}`, name);
    const release = path.join('engine', 'target', 'release', name);
    expect(stderr.mock.calls).toEqual([
      [
        `\nNo engine binary in ${bin} or ${release}. Tests that pass their own environment look only there, ` +
          'not at NITPICKER_ENGINE or a debug build, so the engine checks they test find nothing. ' +
          'Run: npm run build:engine\n',
      ],
    ]);
    expect(existsSync(path.join(root, '.git/nitpicker-engine'))).toBe(false);
    expect(existsSync(path.join(root, 'engine/target'))).toBe(false);
  });

  it.each(['off', '/explicit/engine'])('preserves explicit engine setting %s', (setting) => {
    const root = project({});
    vi.stubEnv('NITPICKER_ENGINE', setting);
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    setup({ config: { root } });
    expect(stderr.mock.calls.some(([text]) => String(text).includes('cache unavailable'))).toBe(
      false,
    );
  });

  it('preserves a binary already installed in the worktree', () => {
    const name = process.platform === 'win32' ? 'nitpicker-engine.exe' : 'nitpicker-engine';
    const root = project({ [`engine/target/release/${name}`]: 'hand built' });
    const stderr = vi.spyOn(process.stderr, 'write').mockReturnValue(true);
    setup({ config: { root } });
    expect(stderr).not.toHaveBeenCalled();
  });
});
