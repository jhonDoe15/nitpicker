import { describe, expect, it } from 'vitest';
import { outsideRootsNotices } from './outside-roots-notice.mts';

describe('outsideRootsNotices', () => {
  it('names a changed TypeScript file that no source or test root covers', () => {
    expect(outsideRootsNotices(['src/a.ts', 'scripts/slop.ts'], {})).toEqual([
      '1 changed TypeScript file is outside layout.sourceRoots and layout.testRoots, so nothing checks it: ' +
        'scripts/slop.ts. Move it under a root or add its folder to layout.sourceRoots; to leave it unchecked, ' +
        'list it in "exclude" in nitpicker.config.json.',
    ]);
  });

  it('lists three files and counts the rest', () => {
    const files = ['lib/d.tsx', 'lib/c.mts', 'lib/b.cts', 'lib/a.ts'];

    expect(outsideRootsNotices(files, {})).toEqual([
      '4 changed TypeScript files are outside layout.sourceRoots and layout.testRoots, so nothing checks them: ' +
        'lib/a.ts, lib/b.cts, lib/c.mts, and 1 more. Move them under a root or add their folders to ' +
        'layout.sourceRoots; to leave them unchecked, list them in "exclude" in nitpicker.config.json.',
    ]);
  });

  it('follows the configured source and test roots', () => {
    const policy = { layout: { sourceRoots: ['server'], testRoots: ['spec'] } };

    expect(outsideRootsNotices(['server/api.ts', 'spec/api.ts'], policy)).toEqual([]);
    expect(outsideRootsNotices(['src/a.ts'], policy)).toHaveLength(1);
  });

  it('stays quiet for files nothing should check', () => {
    const files = [
      'vite.config.ts',
      'types/global.d.ts',
      '.storybook/main.ts',
      'dist/out.ts',
      'node_modules/x/index.ts',
      'readme.md',
      'scripts/tool.js',
    ];

    expect(outsideRootsNotices(files, {})).toEqual([]);
  });

  it('stays quiet for folders the project excludes', () => {
    expect(outsideRootsNotices(['lib/a.ts'], { exclude: ['lib/**'] })).toEqual([]);
  });
});

describe('outsideRootsNotices without a configured layout', () => {
  it('uses the default roots when there is no head policy', () => {
    expect(outsideRootsNotices(['src/a.ts', 'lib/b.ts'], undefined)).toHaveLength(1);
  });

  it('covers every file when the project root is a source root', () => {
    expect(outsideRootsNotices(['lib/b.ts'], { layout: { sourceRoots: ['.'] } })).toEqual([]);
  });
});
