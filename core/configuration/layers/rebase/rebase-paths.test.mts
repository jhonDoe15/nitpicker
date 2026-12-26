import { describe, expect, it } from 'vitest';
import { rebasedSettings } from './rebase-paths.mts';

const MEMBER = ['packages', 'a'];

function rebased(config: object) {
  return rebasedSettings(config, MEMBER);
}

describe('root settings rebased onto a member folder', () => {
  it('keeps values that are not of the expected shape', () => {
    const config = {
      exclude: 'x',
      customRules: 1,
      exceptions: 'none',
      legacyInventory: 3,
      layout: 'flat',
      testConsole: false,
      python: 'off',
      kotlin: 2,
    };

    expect(rebased(config)).toEqual(config);
  });

  it('keeps an empty layout glob list but drops an empty folder list', () => {
    expect([
      rebased({ layout: { entryPoints: [], sharedRoots: [], sourceRoots: [] } }),
      rebased({ layout: { sourceRoots: ['packages/b/src'], naming: 'kebab' } }),
      rebased({ layout: { excludedGlobs: ['packages/b/**'] } }),
    ]).toEqual([
      { layout: { entryPoints: [], sharedRoots: [] } },
      { layout: { naming: 'kebab' } },
      undefined,
    ]);
  });

  it('reads an escaped brace or comma as text, not as the end of a group', () => {
    expect([
      rebased({ exclude: ['{packages/a,libs/\\}x}/src/**'] }),
      rebased({ exclude: ['{packages/a\\,libs,b}/src/**'] }),
    ]).toEqual([{ exclude: ['src/**'] }, undefined]);
  });

  it('keeps exceptions without paths and drops the ones for other folders', () => {
    const reason = { rule: 'r' };

    expect([
      rebased({ exceptions: [reason, { rule: 's', paths: ['packages/b/x.ts'] }] }),
      rebased({ exceptions: [{ rule: 's', paths: ['packages/b/x.ts'] }] }),
    ]).toEqual([{ exceptions: [reason] }, undefined]);
  });

  it('rebases the paths of the python and kotlin sections', () => {
    const section = {
      sourceRoots: ['packages/a/src'],
      entryPoints: ['packages/a/main.py'],
      exceptions: [{ rule: 'r', paths: ['packages/a/x'] }],
      detektConfig: 'packages/a/detekt.yml',
      other: 'kept',
    };
    const moved = {
      sourceRoots: ['src'],
      entryPoints: ['main.py'],
      exceptions: [{ rule: 'r', paths: ['x'] }],
      detektConfig: 'detekt.yml',
      other: 'kept',
    };

    expect(rebased({ python: section, kotlin: { ...section, detektConfig: 5 } })).toEqual({
      python: moved,
      kotlin: { ...moved, detektConfig: 5 },
    });
  });

  it('rebases what the test console allows and leaves its other keys', () => {
    const allow = [{ contains: 'x', paths: ['packages/a/test'] }];

    expect(rebased({ testConsole: { allow, mode: 'fail' } })).toEqual({
      testConsole: { allow: [{ contains: 'x', paths: ['test'] }], mode: 'fail' },
    });
  });
});
