import { describe, expect, it } from 'vitest';
import { SAMPLE_LIMIT, conventionChoices, detectConventions } from './detect.mts';
import type { Convention, Counts } from './convention-types.mts';
import {
  COLUMNS,
  describeConventions,
  ignoredChoiceNote,
  isValidChoice,
  validateConventions,
} from './settings.mts';
import { groupJoinLengths } from './lines.mts';
import { usesConfigRetries } from './tool-precedence.mts';

const indentation = {
  id: 'demo.indentation',
  label: 'Demo indentation',
  options: ['2', '4'],
  optionLabels: { 2: '2 spaces', 4: '4 spaces' },
  fallback: '2',
  files: ['**/*.demo'],
  measure: (text: string) => /^( +)\S/m.exec(text)?.[1]?.length.toString(),
};

const sourceOf = (files: Record<string, string>) => ({
  paths: () => Object.keys(files),
  readMany: (paths: readonly string[]) =>
    new Map(paths.map((file): [string, string | undefined] => [file, files[file]])),
});

const detect = (
  files: Record<string, string>,
  options: Partial<Parameters<typeof detectConventions>[0]> = {},
) => detectConventions({ definitions: [indentation], source: sourceOf(files), ...options });

describe('detectConventions', () => {
  it('follows the option most files use', () => {
    const result = detect({
      'a.demo': '{\n    x\n}',
      'b.demo': '{\n    y\n}',
      'c.demo': '{\n  z\n}',
    });

    expect(result['demo.indentation']).toEqual({
      choice: '4',
      source: 'majority',
      counts: { 2: 1, 4: 2 },
      files: 3,
    });
  });

  it('hands the path of the file to measure', () => {
    const byFolder = {
      ...indentation,
      measure: (_text: string | undefined, file: string) => (file.startsWith('tests/') ? '4' : '2'),
    };
    const result = detectConventions({
      definitions: [byFolder],
      source: sourceOf({ 'tests/a.demo': 'x', 'tests/b.demo': 'x', 'src/c.demo': 'x' }),
    });

    expect(result['demo.indentation']?.counts).toEqual({ 2: 1, 4: 2 });
  });

  it('falls back to the preset default on a tie or with nothing to measure', () => {
    expect(detect({ 'a.demo': '{\n    x\n}', 'b.demo': '{\n  y\n}' })['demo.indentation']).toEqual({
      choice: '2',
      source: 'default',
      counts: { 2: 1, 4: 1 },
      files: 2,
    });
    expect(detect({ 'a.txt': '{\n    x\n}' })['demo.indentation']).toEqual({
      choice: '2',
      source: 'default',
      counts: { 2: 0, 4: 0 },
      files: 0,
    });
  });

  it('uses a pinned value without reading files', () => {
    const source = {
      paths: () => ['a.demo'],
      readMany: (paths: readonly string[]) => {
        expect(paths).toEqual([]);
        return new Map();
      },
    };

    expect(
      detectConventions({
        definitions: [indentation],
        source,
        pinned: { 'demo.indentation': '4' },
      }),
    ).toEqual({ 'demo.indentation': { choice: '4', source: 'pinned', counts: {} } });
  });

  it('skips excluded paths and files no option matches', () => {
    const result = detect(
      {
        'gen/a.demo': '{\n    x\n}',
        'gen/b.demo': '{\n    x\n}',
        'c.demo': '{\n  z\n}',
        'd.demo': 'flat',
      },
      { exclude: ['gen/**'] },
    );

    expect(result['demo.indentation']).toEqual({
      choice: '2',
      source: 'majority',
      counts: { 2: 1, 4: 0 },
      files: 2,
    });
  });

  it('samples evenly across a large tree', () => {
    const files = Object.fromEntries(
      Array.from({ length: SAMPLE_LIMIT * 2 }, (_, index) => [
        `f${String(index).padStart(4, '0')}.demo`,
        index < SAMPLE_LIMIT ? '{\n  x\n}' : '{\n    x\n}',
      ]),
    );

    expect(detect(files)['demo.indentation']?.counts).toEqual({ 2: 200, 4: 200 });
  });

  it('carries only the choices that differ from the preset default', () => {
    expect(conventionChoices(detect({ 'a.demo': '{\n    x\n}' }), [indentation])).toEqual({
      'demo.indentation': '4',
    });
    expect(conventionChoices(detect({ 'a.demo': '{\n  x\n}' }), [indentation])).toEqual({});
  });
});

describe('conventions that collect names', () => {
  const helpers = {
    id: 'demo.helpers',
    label: 'Demo helpers',
    kind: 'names',
    minFiles: 2,
    fallback: [],
    files: ['**/*.demo'],
    measure: (text: string | undefined) =>
      (text ?? '').split(' ').filter((word: string) => word.startsWith('check')),
  };
  const detectNames = (files: Record<string, string>, definition: Convention = helpers) =>
    detectConventions({ definitions: [definition], source: sourceOf(files) })[definition.id];

  it('keeps the names found in at least minFiles files, sorted', () => {
    expect(
      detectNames({
        'a.demo': 'checkB checkA checkA',
        'b.demo': 'checkB checkA other',
        'c.demo': 'checkC',
      }),
    ).toEqual({
      choice: ['checkA', 'checkB'],
      source: 'majority',
      counts: { checkA: 2, checkB: 2, checkC: 1 },
      files: 3,
    });
  });

  it('falls back to no names when none is common enough', () => {
    expect(detectNames({ 'a.demo': 'checkA', 'b.demo': 'checkB' })).toEqual({
      choice: [],
      source: 'default',
      counts: { checkA: 1, checkB: 1 },
      files: 2,
    });
  });

  it('lets the convention choose among the counted evidence and sample more files', () => {
    const proven = {
      ...helpers,
      sampleLimit: 3,
      choose: (counts: Counts) =>
        Object.keys(counts).filter((name) => (counts[name] ?? 0) >= 2 && name === 'checkA'),
    };

    expect(
      detectNames(
        {
          'a.demo': 'checkA checkB',
          'b.demo': 'checkA checkB',
          'c.demo': 'checkA',
          'd.demo': 'checkA',
        },
        proven,
      ),
    ).toEqual({
      choice: ['checkA'],
      source: 'majority',
      counts: { checkA: 3, checkB: 2 },
      files: 3,
    });
  });

  it('is carried to the policy only when names were found, and described by its list', () => {
    const found = {
      'demo.helpers': { choice: ['checkA', 'checkB'], source: 'majority', counts: {}, files: 3 },
    };

    expect(conventionChoices(found, [helpers])).toEqual({ 'demo.helpers': ['checkA', 'checkB'] });
    expect(
      conventionChoices({ 'demo.helpers': { choice: [], source: 'default' } }, [helpers]),
    ).toEqual({});
    expect(describeConventions(found, [helpers])).toEqual([
      'Demo helpers: checkA, checkB (final call of at least 2 of 3 measured files)',
    ]);
    expect(
      describeConventions(
        { 'demo.helpers': { choice: ['checkA'], source: 'pinned', counts: {} } },
        [helpers],
      ),
    ).toEqual(['Demo helpers: checkA (set in nitpicker.config.json)']);
  });

  it('validates a pin as a list of names', () => {
    const validate = (pin: unknown) => () => {
      validateConventions({ 'demo.helpers': pin }, [helpers]);
    };
    const message = '"conventions.demo.helpers" must be a list of function names';

    expect(validate(['checkA', 'check_b'])).not.toThrow();
    expect(validate([])).not.toThrow();
    expect(validate(['a b'])).toThrow(message);
    expect(validate('checkA')).toThrow(message);
  });
});

describe('convention settings', () => {
  it('accepts known conventions and their options only', () => {
    expect(() => {
      validateConventions({ 'demo.indentation': '4' }, [indentation]);
    }).not.toThrow();
    expect(() => {
      validateConventions({ 'demo.tabs': '4' }, [indentation]);
    }).toThrow(/unknown convention "demo.tabs"\. Allowed conventions: demo.indentation/);
    expect(() => {
      validateConventions({ 'demo.indentation': 3 }, [indentation]);
    }).toThrow(/"conventions.demo.indentation" must be one of: "2", "4"/);
    expect(() => {
      validateConventions([], [indentation]);
    }).toThrow(/must be an object/);
  });

  it('describes where each choice came from', () => {
    const lines = describeConventions(
      {
        ...detect({ 'a.demo': '{\n    x\n}', 'b.demo': '{\n    x\n}', 'c.demo': '{\n  x\n}' }),
      },
      [indentation],
    );

    expect(lines).toEqual(['Demo indentation: 4 spaces (used by 2 of 3 measured files)']);
    expect(
      describeConventions({ 'demo.indentation': { choice: '4', source: 'pinned', counts: {} } }, [
        indentation,
      ]),
    ).toEqual(['Demo indentation: 4 spaces (set in nitpicker.config.json)']);
    expect(describeConventions(detect({}), [indentation])).toEqual([
      'Demo indentation: 2 spaces (preset default; no files to measure)',
    ]);
  });
});

describe('evidence thresholds', () => {
  const strict = { ...indentation, minVotes: 3, strictMajority: true };
  const code = (width: number) => `{\n${' '.repeat(width)}x\n}`;
  const ruled = (files: Record<string, string>) =>
    detect(files, { definitions: [strict] })[strict.id];

  it('needs the minimum number of voting files', () => {
    expect(ruled({ 'a.demo': code(4), 'b.demo': code(4) })).toEqual({
      choice: '2',
      source: 'default',
      counts: { 2: 0, 4: 2 },
      files: 2,
    });
    expect(ruled({ 'a.demo': code(4), 'b.demo': code(4), 'c.demo': code(4) })?.choice).toBe('4');
  });

  it('counts only the files that vote, not the files that were sampled', () => {
    const files = { 'a.demo': code(4), 'b.demo': code(4), 'c.demo': code(4), 'd.demo': 'flat' };

    expect(ruled(files)).toEqual({
      choice: '4',
      source: 'majority',
      counts: { 2: 0, 4: 3 },
      files: 4,
    });
  });

  it('needs more than half of the votes, not just the most', () => {
    const threeWays = { ...strict, options: ['2', '4', '8'], optionLabels: {} };
    const result = detectConventions({
      definitions: [threeWays],
      source: sourceOf({
        'a.demo': code(4),
        'b.demo': code(4),
        'c.demo': code(2),
        'd.demo': code(2),
        'e.demo': code(2),
        'f.demo': code(8),
        'g.demo': code(8),
      }),
    });

    expect(result[strict.id]).toEqual({
      choice: '2',
      source: 'default',
      counts: { 2: 3, 4: 2, 8: 2 },
      files: 7,
    });
  });

  it('needs the minimum share of the votes', () => {
    const shared = { ...indentation, minShare: 0.9 };
    const ruling = (four: number, two: number) => {
      const files = Array.from({ length: four + two }, (_, index): [string, string] => [
        `f${String(index)}.demo`,
        code(index < four ? 4 : 2),
      ]);
      const entry = detect(Object.fromEntries(files), { definitions: [shared] })[shared.id];
      return `${String(entry?.choice)} by ${String(entry?.source)}`;
    };

    expect([ruling(17, 2), ruling(18, 2)]).toEqual(['2 by default', '4 by majority']);
  });

  it('keeps the plain plurality for a convention without thresholds', () => {
    expect(
      detect({ 'a.demo': code(4), 'b.demo': code(2), 'c.demo': code(4) })[indentation.id]?.choice,
    ).toBe('4');
  });
});

describe('open-ended values', () => {
  const width = {
    ...indentation,
    id: 'demo.width',
    label: 'Demo width',
    options: ['100', '120'],
    optionLabels: { 100: '100 columns' },
    ...COLUMNS,
  };

  it('accepts a pin of any number of columns', () => {
    const validate = (pin: unknown) => () => {
      validateConventions({ 'demo.width': pin }, [width]);
    };

    expect(validate('110')).not.toThrow();
    expect(validate('100')).not.toThrow();
  });

  it.each(['0', '1', '1000', '-5', '12.5', 'wide', 110, undefined])(
    'rejects the width pin %j',
    (pin) => {
      expect(() => {
        validateConventions({ 'demo.width': pin }, [width]);
      }).toThrow(
        '"conventions.demo.width" must be one of: "100", "120", or another number of columns',
      );
    },
  );

  it('carries a value read from an opted-in config even when it equals the fallback', () => {
    const found = {
      'demo.width': {
        choice: '100',
        source: 'project',
        followsConfig: true,
        from: 'your config',
        counts: {},
      },
    };
    const measured = { 'demo.width': { choice: '100', source: 'default', counts: {} } };

    expect(conventionChoices(found, [{ ...width, fallback: '100' }])).toEqual({
      'demo.width': '100',
    });
    expect(conventionChoices(measured, [{ ...width, fallback: '100' }])).toEqual({});
  });

  it('carries such a value to the policy and describes it with its unit', () => {
    const found = {
      'demo.width': { choice: '110', source: 'project', from: 'your config', counts: {} },
    };

    expect(conventionChoices(found, [{ ...width, fallback: '100' }])).toEqual({
      'demo.width': '110',
    });
    expect(describeConventions(found, [width])).toEqual([
      'Demo width: 110 columns (from your config)',
    ]);
    expect(
      describeConventions({ 'demo.width': { ...found['demo.width'], overrides: '120' } }, [width]),
    ).toEqual([
      'Demo width: 110 columns (from your config, overriding the pin of 120 columns in nitpicker.config.json)',
    ]);
  });
});

describe('convention settings without optional details', () => {
  const bare = {
    id: 'demo.bare',
    label: 'Demo bare',
    options: [],
    fallback: 'a',
    files: ['**/*.demo'],
  };
  const unlisted = { ...bare, options: undefined, kind: 'other' };
  const counted = { ...bare, id: 'demo.sized', label: 'Demo sized', minFiles: 3 };
  const sized = { ...counted, minUnit: 'votes' };

  it('rejects a choice when no option or pattern is declared', () => {
    expect(isValidChoice(bare, 'a')).toBe(false);
    expect(isValidChoice(unlisted, 'a')).toBe(false);
    expect(isValidChoice(undefined, 'a')).toBe(false);
    expect(isValidChoice({ ...bare, valuePattern: /^\d+$/u }, 12)).toBe(false);
  });

  it('lists no options and an empty unit in the rejection of a pattern choice', () => {
    expect(() => {
      validateConventions({ [bare.id]: 'a' }, [{ ...bare, valuePattern: /^\d+$/u }]);
    }).toThrow('"conventions.demo.bare" must be one of: , or another number of ');
  });

  it('describes a convention that was not detected', () => {
    expect(describeConventions({}, [{ ...bare, optionLabels: { undefined: 'nothing' } }])).toEqual([
      'Demo bare: nothing (preset default; no files to measure)',
    ]);
  });

  it('describes a tie between measured files', () => {
    const tied = { [bare.id]: { choice: 'a', source: 'default', counts: { a: 1, b: 1 } } };

    expect(describeConventions(tied, [bare])).toEqual([
      'Demo bare: a (preset default; no clear majority)',
    ]);
  });

  it('describes a project choice that names no origin', () => {
    expect(describeConventions({ [bare.id]: { choice: 'a', source: 'project' } }, [bare])).toEqual([
      'Demo bare: a (from )',
    ]);
  });

  it('measures what a final call of names needed, with or without a unit', () => {
    const found = { 'demo.sized': { choice: ['x', 'y'], source: 'default', files: 5 } };

    expect(describeConventions(found, [sized])).toEqual([
      'Demo sized: x, y (final call of at least 3 votes in 5 measured files)',
    ]);
    expect(describeConventions(found, [counted])).toEqual([
      'Demo sized: x, y (final call of at least 3 of 5 measured files)',
    ]);
  });

  it('names the allowed choices of an ignored one by range or by option', () => {
    const entry = { choice: 'b', from: 'the project' };

    expect(ignoredChoiceNote({ ...bare, range: 'any letter' }, entry)).toBe(
      'Ignoring the demo bare of b from the project: it must be any letter',
    );
    expect(ignoredChoiceNote({ ...bare, options: ['a', 'c'] }, entry)).toBe(
      'Ignoring the demo bare of b from the project: it must be "a", "c"',
    );
    expect(ignoredChoiceNote(bare, entry)).toBe(
      'Ignoring the demo bare of b from the project: it must be ',
    );
  });
});

describe('bracket groups of lines', () => {
  const OPENER = 'foo(';
  const brackets = { opener: /\($/u, closer: /^\)/u, skip: /^\s*\/\//u };

  it('measures the length of a group joined onto one line', () => {
    expect(groupJoinLengths([OPENER, '  a,', '  b', ')'], brackets)).toEqual([9]);
  });

  it('ignores an opener that is never closed and groups holding a skipped line', () => {
    expect(groupJoinLengths([OPENER, '  a'], brackets)).toEqual([]);
    expect(groupJoinLengths([OPENER, '  // a', '  b', ')'], brackets)).toEqual([]);
  });
});

describe('tool precedence retries', () => {
  it('retries with the project config only when it is listed before nitpicker or alone', () => {
    expect(usesConfigRetries({ tests: ['project', 'nitpicker'] })).toBe(true);
    expect(usesConfigRetries({ tests: ['nitpicker', 'project'] })).toBe(false);
    expect(usesConfigRetries({ tests: 'project' })).toBe(false);
    expect(usesConfigRetries(undefined)).toBe(false);
  });
});
