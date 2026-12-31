import { describe, expect, it } from 'vitest';
import { enableCompileCache, requiredSwitchCheck, withCompileCache } from './environment.mts';

const CACHE_DIRECTORY: unknown = expect.stringMatching(/nitpicker-node-compile-cache$/u);

describe('the subprocess environment', () => {
  it('reuses compiled modules across tool processes unless the caller chose a cache', () => {
    expect(withCompileCache({ PATH: '/bin' })).toEqual({
      NODE_COMPILE_CACHE: CACHE_DIRECTORY,
      PATH: '/bin',
    });
    expect(withCompileCache({ NODE_COMPILE_CACHE: '/cache' })['NODE_COMPILE_CACHE']).toBe('/cache');
  });

  it("keeps this process's compiled modules where the runtime can, and does nothing under Deno", () => {
    const folders: string[] = [];
    enableCompileCache({ enableCompileCache: (folder) => folders.push(folder) });

    expect(folders).toEqual([CACHE_DIRECTORY]);
    expect(() => {
      enableCompileCache({});
    }).not.toThrow();
  });
});

describe('a required engine switch', () => {
  it('throws with the reason and cause only when the switch says required', () => {
    const check = requiredSwitchCheck('NITPICKER_DEMO_ENGINE');
    const cause = new Error('no binary');

    expect(() => {
      check({ NITPICKER_DEMO_ENGINE: 'required' }, 'the engine is missing', cause);
    }).toThrow(new Error('NITPICKER_DEMO_ENGINE=required, but the engine is missing', { cause }));
    expect(() => {
      check({ NITPICKER_DEMO_ENGINE: 'on' }, 'the engine is missing');
      check({}, 'the engine is missing');
    }).not.toThrow();
  });
});
