import { describe, expect, it } from 'vitest';
import { builtInExcludedGlobs } from '../../../languages/typescript/preset/layout.mts';
import { callUntyped } from '../../../shared/values/boundaries/untyped-call.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { baseConfigCoveringHead } from './base-coverage.mts';

describe('baseConfigCoveringHead', () => {
  it('keeps a config whose layout and excludes the head does not widen', () => {
    const config = { preset: 'java', exclude: ['build/**'] };

    expect(baseConfigCoveringHead(config, config)).toEqual(config);
    expect(baseConfigCoveringHead({}, {})).toEqual({});
  });

  it('adds the roots the head adds, so the base reads the same folders', () => {
    expect(
      baseConfigCoveringHead(
        { layout: { sourceRoots: ['core'] } },
        { layout: { sourceRoots: ['core', 'shared'], testRoots: ['spec'] } },
      ),
    ).toEqual({
      layout: {
        sourceRoots: ['core', 'shared'],
        testRoots: ['test', 'tests', '__tests__', 'spec'],
      },
    });
  });

  it('adds the default roots without e2e, so the base never runs end-to-end specs', () => {
    expect(baseConfigCoveringHead({ layout: { testRoots: ['spec'] } }, {})).toEqual({
      layout: { testRoots: ['spec', 'test', 'tests', '__tests__'] },
    });
    expect(
      baseConfigCoveringHead({}, { layout: { testRoots: ['test', 'tests', '__tests__', 'e2e'] } }),
    ).toEqual({});
  });

  it('keeps only the exclusions and entry points both sides declare', () => {
    expect(
      baseConfigCoveringHead(
        {
          exclude: ['vendor/**', 'legacy/**'],
          layout: { excludedGlobs: ['dist/**', 'gen/**'], entryPoints: ['bin/a.mjs', 'bin/b.mjs'] },
        },
        {
          exclude: ['vendor/**', 'new/**'],
          layout: { excludedGlobs: ['dist/**'], entryPoints: ['bin/a.mjs'] },
        },
      ),
    ).toEqual({
      exclude: ['vendor/**'],
      layout: { excludedGlobs: ['dist/**'], entryPoints: ['bin/a.mjs'] },
    });
  });

  it('narrows the built-in exclusions when the head replaces them with fewer', () => {
    expect(baseConfigCoveringHead({}, { layout: { excludedGlobs: ['dist/**'] } }).layout).toEqual({
      excludedGlobs: builtInExcludedGlobs.filter((glob) => glob === 'dist/**'),
    });
  });

  it('measures the base with the stricter side of every listed key', () => {
    const exception = (paths: string[]) => ({ rule: 'file-lines-limit', paths, reason: 'Legacy' });

    expect(
      baseConfigCoveringHead(
        {
          disable: ['mutation', 'crap'],
          exceptions: [exception(['src/a/**', 'src/b/**']), { ...exception(['x/**']), rule: 'r' }],
          thresholds: { fileLines: 500, crapLimit: 6 },
        },
        {
          disable: ['mutation'],
          exceptions: [exception(['src/b/**'])],
          thresholds: { lineLength: 100 },
        },
      ),
    ).toEqual({
      disable: ['mutation'],
      exceptions: [exception(['src/b/**'])],
      thresholds: { fileLines: 300, crapLimit: 6, lineLength: 100 },
    });
  });

  it('keeps only the exceptions of the same function and name in the head', () => {
    const exception = (extra: Record<string, unknown>) => ({
      rule: 'function-lines-limit',
      paths: ['src/a.py'],
      reason: 'Legacy',
      ...extra,
    });

    expect(
      baseConfigCoveringHead(
        {
          exceptions: [
            exception({ function: 'old' }),
            exception({ function: 'kept' }),
            exception({ name: 'n' }),
          ],
        },
        {
          exceptions: [
            exception({ function: 'kept' }),
            exception({ function: 'other' }),
            exception({}),
          ],
        },
      ).exceptions,
    ).toEqual([exception({ function: 'kept' })]);
  });

  it('measures the base with the stricter slow test budget, a missing side being the default', () => {
    expect(
      baseConfigCoveringHead(
        { thresholds: { unitTestSeconds: 2, integrationTestSeconds: 60 } },
        { thresholds: { unitTestSeconds: 9 } },
      ).thresholds,
    ).toEqual({ unitTestSeconds: 2, integrationTestSeconds: 30 });
    expect(
      baseConfigCoveringHead({ thresholds: {} }, { thresholds: { unitTestSeconds: 9 } }).thresholds,
    ).toEqual({ unitTestSeconds: 5 });
  });

  it('takes the default of the preset for a structure limit that one side does not set', () => {
    const classes = { classMethods: 3, classFields: 30, inheritanceDepth: 1, folderDepth: 2 };

    expect(
      baseConfigCoveringHead({ preset: 'java' }, { preset: 'java', thresholds: classes })
        .thresholds,
    ).toEqual({ classMethods: 3, classFields: 10, inheritanceDepth: 1, folderDepth: 2 });
    expect(baseConfigCoveringHead({ thresholds: { folderDepth: 3 } }, {}).thresholds).toEqual({
      folderDepth: 1,
    });
    expect(
      baseConfigCoveringHead({ preset: 'kotlin', thresholds: { folderDepth: 7 } }, {}).thresholds,
    ).toEqual({ folderDepth: 4 });
  });

  it('ignores a threshold that is not a number, as if it were not set', () => {
    const covering = callUntyped(
      baseConfigCoveringHead,
      { thresholds: { unitTestSeconds: 'slow' } },
      { thresholds: { unitTestSeconds: 4 } },
    );

    expect(fieldOf(covering, 'thresholds')).toEqual({ unitTestSeconds: 4 });
  });

  it('measures the base with the duplicate-scan folders of the head and keeps its other keys', () => {
    const head = { duplicates: { skippedFolders: ['build'] } };

    expect(
      baseConfigCoveringHead({ preset: 'java', duplicates: { skippedFolders: [] } }, head),
    ).toEqual({ preset: 'java', duplicates: { skippedFolders: ['build'] } });
    expect(baseConfigCoveringHead({ preset: 'java' }, head)).toEqual({
      preset: 'java',
      duplicates: { skippedFolders: ['build'] },
    });
    expect(baseConfigCoveringHead({ duplicates: { skippedFolders: ['dist'] } }, {})).toEqual({});
  });

  it('measures the base with the compiler of the head, so both sides ask one compiler', () => {
    const tsrs = { tools: { typescript: { compiler: 'tsrs', engine: 'native' } } };
    const base = { preset: 'typescript', tools: { typescript: { engine: 'native' } } };

    expect(baseConfigCoveringHead(base, tsrs)).toEqual({ preset: 'typescript', ...tsrs });
    expect(baseConfigCoveringHead(tsrs, { tools: { typescript: { compiler: 'tsgo' } } })).toEqual({
      tools: { typescript: { compiler: 'tsgo', engine: 'native' } },
    });
    expect(baseConfigCoveringHead(tsrs, {})).toEqual({
      tools: { typescript: { engine: 'native' } },
    });
    expect(baseConfigCoveringHead(base, {})).toEqual(base);
    expect(
      baseConfigCoveringHead({ tools: {} }, { tools: { typescript: { compiler: 'tsgo' } } }),
    ).toEqual({ tools: { typescript: { compiler: 'tsgo' } } });
  });

  it.each([
    [['log'], undefined, []],
    [['log'], [], []],
    [['log'], ['report'], ['report']],
    [['report'], ['log'], ['report']],
    [['log'], ['log'], ['log']],
    [['report', 'log'], ['log'], ['report', 'log']],
    [[], ['log'], []],
  ])('measures the base with what both sides accept: %j and %j', (base, head, both) => {
    const accepting = (accept: readonly string[]) => ({
      rules: { 'failed-read-as-empty': { accept } },
    });

    expect(
      baseConfigCoveringHead(accepting(base), head === undefined ? {} : accepting(head)),
    ).toEqual(accepting(both));
  });

  it('leaves a base without settings of rules strict when the head accepts more', () => {
    const rules = { 'failed-read-as-empty': { accept: ['log'] } };

    expect(baseConfigCoveringHead({}, { rules })).toEqual({});
    expect(baseConfigCoveringHead({ rules: {} }, { rules })).toEqual({ rules: {} });
  });

  it('measures the base with the python entry points both sides declare', () => {
    expect(
      baseConfigCoveringHead(
        { python: { entryPoints: ['src/a.py', 'src/b.py'] } },
        { python: { entryPoints: ['src/b.py', 'src/c.py'] } },
      ).python,
    ).toEqual({ entryPoints: ['src/b.py'] });
  });

  it('keeps no python entry point when the head declares no python section', () => {
    expect(baseConfigCoveringHead({ python: { entryPoints: ['src/a.py'] } }, {}).python).toEqual({
      entryPoints: [],
    });
  });

  it('keeps no excluded or disabled name that the head does not declare', () => {
    expect(baseConfigCoveringHead({ exclude: ['vendor/**'], disable: ['knip'] }, {})).toEqual({
      exclude: [],
      disable: [],
    });
  });

  it('keeps the python settings both sides declare, one key at a time', () => {
    const skipped = { rule: 'F401', paths: ['src/a.py'], reason: 'r' };

    expect(
      baseConfigCoveringHead({ python: { exceptions: [skipped] } }, { python: {} }).python,
    ).toEqual({ exceptions: [] });
    expect(
      baseConfigCoveringHead(
        { python: { exceptions: [skipped], entryPoints: ['src/a.py'] } },
        { python: { exceptions: [skipped], entryPoints: ['src/a.py'] } },
      ).python,
    ).toEqual({ exceptions: [skipped], entryPoints: ['src/a.py'] });
  });
});
