import path from 'node:path';
import { afterEach, expect, it, vi } from 'vitest';
import { prepareEngine } from '../build-engine.mts';

vi.mock('../build-engine.mts', () => ({ prepareEngine: vi.fn() }));

const originalArguments = [...process.argv];

afterEach(() => {
  process.argv = [...originalArguments];
  vi.restoreAllMocks();
  vi.clearAllMocks();
  vi.resetModules();
});

it.each([false, true])('prepares the engine only for direct invocation (%s)', async (direct) => {
  vi.resetModules();
  vi.mocked(prepareEngine).mockReturnValue('/fixture/engine/nitpicker-engine');
  process.argv[1] = path.join(import.meta.dirname, direct ? 'cli.mts' : 'cli.test.mts');
  const stdout = vi.spyOn(process.stdout, 'write').mockReturnValue(true);

  await import('./cli.mts');

  if (direct) {
    expect(prepareEngine).toHaveBeenCalledExactlyOnceWith(
      path.resolve(import.meta.dirname, '../../..') + path.sep,
    );
    expect(stdout).toHaveBeenCalledExactlyOnceWith(
      'Engine ready: /fixture/engine/nitpicker-engine\n',
    );
  } else {
    expect(prepareEngine).not.toHaveBeenCalled();
    expect(stdout).not.toHaveBeenCalled();
  }
});
