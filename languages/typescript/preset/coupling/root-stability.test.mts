import { describe, expect, it } from 'vitest';
import { stabilityUnits, typescriptFeatureLayout } from './features/feature-layout.mts';

describe('stability units for a project whose code sits at the root', () => {
  const units = stabilityUnits({
    sourceRoot: '.',
    sharedRoots: [],
    roleOf: () => ({ kind: 'other' }),
  });

  it('groups a file by its top folder and treats root files as wiring', () => {
    expect(units.groupOf('lib/a.js')).toBe('lib');
    expect(units.groupOf('lib/deep/b.js')).toBe('lib');
    expect(units.groupOf('index.js')).toBe('index.js');
    expect(units.roleOf('index.js')).toEqual({ kind: 'wiring' });
    expect(units.roleOf('lib/a.js')).toEqual({ kind: 'other' });
  });

  it('keeps the named-root grouping', () => {
    const named = stabilityUnits({
      sourceRoot: 'src',
      sharedRoots: [],
      roleOf: () => ({ kind: 'other' }),
    });

    expect(named.groupOf('src/lib/a.ts')).toBe('src/lib');
    expect(named.groupOf('src/index.ts')).toBe('src/index.ts');
  });

  it('groups a composition-root folder as wiring, and files outside the roots by folder', () => {
    const named = stabilityUnits({
      sourceRoot: 'src',
      sharedRoots: [],
      roleOf: () => ({ kind: 'other' }),
    });

    expect(named.groupOf('src/composition-root/wire.ts')).toBe('src/composition-root');
    expect(named.roleOf('src/composition-root/wire.ts')).toEqual({ kind: 'wiring' });
    expect(named.groupOf('tools/build/run.ts')).toBe('tools/build');
    expect(named.roleOf('tools/build/run.ts')).toEqual({ kind: 'other' });
  });
});

describe('typescriptFeatureLayout', () => {
  it('derives both roots from the source roots when the layout names none', () => {
    expect(typescriptFeatureLayout({}, ['src'])).toEqual({
      sharedRoots: ['**/src/main/shared'],
      featureRoots: ['**/src/main/features'],
      sharedInsideFeatures: false,
    });
  });

  it('uses the roots the layout configures', () => {
    expect(
      typescriptFeatureLayout({ sharedRoots: ['lib/shared'], featureRoots: ['lib/features'] }, [
        'src',
      ]),
    ).toEqual({
      sharedRoots: ['lib/shared'],
      featureRoots: ['lib/features'],
      sharedInsideFeatures: true,
    });
  });
});
