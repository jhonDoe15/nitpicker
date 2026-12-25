import { describe, expect, it } from 'vitest';
import { parseUnifiedDiff, type Hunk } from '../patch/unified-diff.mts';
import { labelHunks } from './label-hunks.mts';

function hunkAt(start: number): Hunk {
  const hunk = parseUnifiedDiff(
    `--- a\n+++ a\n@@ -${String(start)},1 +${String(start)},1 @@\n-x\n+y\n`,
  )[0]?.hunks[0];
  if (hunk === undefined) {
    throw new Error('the test patch has no hunk');
  }
  return hunk;
}

function insertionAfter(line: number): Hunk {
  const hunk = parseUnifiedDiff(
    `--- a\n+++ a\n@@ -${String(line)},1 +${String(line)},2 @@\n x\n+y\n`,
  )[0]?.hunks[0];
  if (hunk === undefined) {
    throw new Error('the test patch has no hunk');
  }
  return hunk;
}

function hunkChanging(first: number, last: number): Hunk {
  const middle = ' m\n'.repeat(last - first - 1);
  const count = String(last - first + 1);
  const hunk = parseUnifiedDiff(
    `--- a\n+++ a\n@@ -${String(first)},${count} +${String(first)},${count} @@\n-a\n+b\n${middle}-c\n+d\n`,
  )[0]?.hunks[0];
  if (hunk === undefined) {
    throw new Error('the test patch has no hunk');
  }
  return hunk;
}

const DIAGNOSTICS = [
  { check: 'MissingOverride', line: 10 },
  { check: 'UnusedMethod', line: 30 },
  { check: 'ClassCanBeStatic', line: 31 },
];

describe('the label of a hunk', () => {
  it.each([
    ['sits on the changed line', 10, ['MissingOverride', 'UnusedMethod'], 'MissingOverride'],
    [
      'is nearest when none sits on the line',
      25,
      ['MissingOverride', 'UnusedMethod'],
      'UnusedMethod',
    ],
    [
      'is the nearest of the checks asked for',
      31,
      ['MissingOverride', 'UnusedMethod'],
      'UnusedMethod',
    ],
  ])('names the check whose diagnostic %s', (_case, line, checks, expected) => {
    expect(labelHunks([hunkAt(line)], DIAGNOSTICS, { checks })[0]?.label).toBe(expected);
  });

  it.each([
    [['MissingOverride'], 'MissingOverride'],
    [['MissingOverride', 'UnusedMethod'], undefined],
  ])('without diagnostics, falls back for the checks %j', (checks, expected) => {
    expect(labelHunks([hunkAt(5)], [], { checks })[0]?.label).toBe(expected);
  });
});

describe('labelHunks', () => {
  it('drops the hunks it cannot name', () => {
    expect(labelHunks([hunkAt(5)], [], { checks: ['A', 'B'] })).toEqual([]);
    expect(labelHunks([hunkAt(10)], DIAGNOSTICS, { checks: ['MissingOverride'] })).toEqual([
      { label: 'MissingOverride', hunk: hunkAt(10), line: 10 },
    ]);
  });
});

describe('labelHunks lines', () => {
  it('carry the line of the nearest diagnostic, not the line of the hunk', () => {
    expect(labelHunks([hunkAt(25)], DIAGNOSTICS, { checks: ['UnusedMethod'] })[0]?.line).toBe(30);
    expect(labelHunks([hunkAt(5)], [], { checks: ['A'] })[0]).not.toHaveProperty('line');
  });
});

describe('labelHunks spans', () => {
  const SPAN = [{ check: 'SaveInLoop', line: 12, endLine: 40 }, ...DIAGNOSTICS];
  const SPANNED = new Set(['SaveInLoop']);

  it('gives every hunk inside a multi-line fix the same label, line and group', () => {
    const labeled = labelHunks([hunkAt(12), hunkAt(25), hunkAt(40)], SPAN, {
      checks: ['SaveInLoop'],
      spanChecks: SPANNED,
    });

    expect(labeled.map(({ label, line, group }) => [label, line, group])).toEqual([
      ['SaveInLoop', 12, 'SaveInLoop:12'],
      ['SaveInLoop', 12, 'SaveInLoop:12'],
      ['SaveInLoop', 12, 'SaveInLoop:12'],
    ]);
  });

  it('leaves a hunk outside the span, or on another check line, to the nearest diagnostic', () => {
    const checks = ['SaveInLoop', 'UnusedMethod'];
    const labeled = labelHunks([hunkAt(41), hunkAt(30)], SPAN, {
      checks: checks,
      spanChecks: SPANNED,
    });

    expect(labeled.map(({ label, group }) => [label, group])).toEqual([
      ['UnusedMethod', undefined],
      ['UnusedMethod', undefined],
    ]);
  });

  it('counts lines added right before or after the span as part of it', () => {
    const hunks = [insertionAfter(11), insertionAfter(40), insertionAfter(41)];
    const labeled = labelHunks(hunks, SPAN, { checks: ['SaveInLoop'], spanChecks: SPANNED });

    expect(labeled.map(({ group }) => group)).toEqual([
      'SaveInLoop:12',
      'SaveInLoop:12',
      undefined,
    ]);
  });

  it('groups only the checks it is told to', () => {
    expect(labelHunks([hunkAt(25)], SPAN, { checks: ['SaveInLoop'] })[0]).not.toHaveProperty(
      'group',
    );
  });
});

describe('labelHunks spans among other fixes', () => {
  const SPANNED = new Set(['SaveInLoop', 'LogConcat', 'Regex', 'Sort']);
  const checks = [...SPANNED];

  it('leaves a one-line fix inside a span to the check reported on that line', () => {
    const diagnostics = [
      { check: 'SaveInLoop', line: 10, endLine: 30 },
      { check: 'LogConcat', line: 20 },
    ];
    const labeled = labelHunks([hunkAt(10), hunkAt(20), hunkAt(30)], diagnostics, {
      checks: checks,
      spanChecks: SPANNED,
    });

    expect(labeled.map(({ label, group }) => [label, group])).toEqual([
      ['SaveInLoop', 'SaveInLoop:10'],
      ['LogConcat', undefined],
      ['SaveInLoop', 'SaveInLoop:10'],
    ]);
  });

  it('joins a hunk that sticks out of a span to that span', () => {
    const diagnostics = [
      { check: 'Sort', line: 9, endLine: 30 },
      { check: 'Regex', line: 8 },
    ];
    const labeled = labelHunks([hunkChanging(8, 10), hunkAt(29)], diagnostics, {
      checks: checks,
      spanChecks: SPANNED,
    });

    expect(labeled.map(({ label, group }) => [label, group])).toEqual([
      ['Regex', 'Sort:9'],
      ['Sort', 'Sort:9'],
    ]);
  });

  it('joins the spans a hunk straddles into one group', () => {
    const diagnostics = [
      { check: 'Sort', line: 5, endLine: 10 },
      { check: 'SaveInLoop', line: 11, endLine: 20 },
    ];
    const hunks = [hunkAt(6), hunkChanging(9, 12), hunkAt(19)];
    const groups = labelHunks(hunks, diagnostics, { checks, spanChecks: SPANNED }).map(
      ({ group }) => group,
    );

    expect(new Set(groups).size).toBe(1);
  });

  it('gives a line added between two equal spans to the span it starts', () => {
    const diagnostics = [
      { check: 'Sort', line: 7, endLine: 10 },
      { check: 'Sort', line: 11, endLine: 14 },
    ];
    const labeled = labelHunks([insertionAfter(10)], diagnostics, {
      checks: checks,
      spanChecks: SPANNED,
    });

    expect(labeled[0]?.group).toBe('Sort:11');
  });
});

describe('labelHunks with the lines each fix edits', () => {
  const OWN = new Set(['SaveInLoop', 'LogConcat', 'Injection']);
  const checks = [...OWN, 'MissingOverride'];

  function groupsOf(
    hunks: readonly Hunk[],
    diagnostics: Parameters<typeof labelHunks>[1],
  ): (readonly [string, string | undefined])[] {
    return labelHunks(hunks, diagnostics, { checks, spanChecks: OWN }).map(
      ({ label, group }) => [label, group] as const,
    );
  }

  it('keeps a hunk of an outer fix out of the group of a fix nested in its statement', () => {
    const diagnostics = [
      {
        check: 'SaveInLoop',
        line: 10,
        endLine: 30,
        edits: [
          [10, 10],
          [22, 22],
          [30, 30],
        ] as const,
      },
      { check: 'LogConcat', line: 20, endLine: 24, edits: [[21, 21]] as const },
    ];

    expect(groupsOf([hunkAt(10), hunkAt(21), hunkAt(22), hunkAt(30)], diagnostics)).toEqual([
      ['SaveInLoop', 'SaveInLoop:10'],
      ['LogConcat', 'LogConcat:20'],
      ['SaveInLoop', 'SaveInLoop:10'],
      ['SaveInLoop', 'SaveInLoop:10'],
    ]);
  });

  it('groups the edits a fix makes outside the statement it is reported on', () => {
    const diagnostics = [
      {
        check: 'Injection',
        line: 5,
        edits: [
          [5, 5],
          [40, 42],
        ] as const,
      },
    ];

    expect(groupsOf([hunkAt(5), hunkChanging(40, 42)], diagnostics)).toEqual([
      ['Injection', 'Injection:5'],
      ['Injection', 'Injection:5'],
    ]);
  });

  it('does not stretch a fix over the class its diagnostic starts', () => {
    const diagnostics = [
      { check: 'Injection', line: 3, endLine: 90, edits: [[3, 3]] as const },
      { check: 'MissingOverride', line: 50 },
    ];

    expect(groupsOf([hunkAt(3), hunkAt(50)], diagnostics)).toEqual([
      ['Injection', 'Injection:3'],
      ['MissingOverride', undefined],
    ]);
  });

  it('counts a line added next to an edited line as part of that fix', () => {
    const diagnostics = [
      {
        check: 'SaveInLoop',
        line: 12,
        edits: [
          [12, 12],
          [20, 20],
        ] as const,
      },
    ];

    expect(groupsOf([insertionAfter(11), hunkAt(20)], diagnostics)).toEqual([
      ['SaveInLoop', 'SaveInLoop:12'],
      ['SaveInLoop', 'SaveInLoop:12'],
    ]);
  });

  it('joins two fixes whose edits one hunk covers', () => {
    const diagnostics = [
      {
        check: 'SaveInLoop',
        line: 10,
        edits: [
          [10, 10],
          [30, 30],
        ] as const,
      },
      {
        check: 'LogConcat',
        line: 12,
        edits: [
          [12, 12],
          [40, 40],
        ] as const,
      },
    ];
    const groups = groupsOf([hunkChanging(10, 12), hunkAt(30), hunkAt(40)], diagnostics).map(
      ([, group]) => group,
    );

    expect(new Set(groups).size).toBe(1);
    expect(groups[0]).toBe('SaveInLoop:10');
  });

  it('leaves a hunk on the line of another check to that check, inside the group', () => {
    const diagnostics = [
      {
        check: 'SaveInLoop',
        line: 10,
        edits: [
          [10, 10],
          [50, 50],
        ] as const,
      },
      { check: 'MissingOverride', line: 50 },
    ];

    expect(groupsOf([hunkAt(10), hunkAt(50)], diagnostics)).toEqual([
      ['SaveInLoop', 'SaveInLoop:10'],
      ['MissingOverride', 'SaveInLoop:10'],
    ]);
  });
});

describe('labelHunks choosing between fixes of one hunk', () => {
  const spanChecks = new Set(['SaveInLoop', 'LogConcat']);
  const checks = ['SaveInLoop', 'LogConcat', 'MissingOverride'];
  const labelsFor = (hunk: Hunk, diagnostics: Parameters<typeof labelHunks>[1]) =>
    labelHunks([hunk], diagnostics, { checks, spanChecks }).map(({ label }) => label);
  const small = { check: 'SaveInLoop', line: 10, edits: [[10, 10] as const] };
  const large = { check: 'LogConcat', line: 10, edits: [[9, 12] as const] };

  it.each([
    ['the smaller one comes first', [small, large]],
    ['the smaller one comes last', [large, small]],
  ])('takes the fix that edits the fewest lines when %s', (_case, diagnostics) => {
    expect(labelsFor(hunkAt(10), diagnostics)).toEqual(['SaveInLoop']);
  });

  it('keeps the first of two equally wide spans that start away from the changed line', () => {
    const diagnostics = [
      { check: 'SaveInLoop', line: 8, endLine: 12 },
      { check: 'LogConcat', line: 9, endLine: 13 },
    ];

    expect(labelsFor(hunkAt(10), diagnostics)).toEqual(['SaveInLoop']);
  });

  it('gives an insertion to another check on its line rather than to a surrounding span', () => {
    const diagnostics = [
      { check: 'SaveInLoop', line: 8, endLine: 12 },
      { check: 'MissingOverride', line: 10 },
    ];

    expect(labelsFor(insertionAfter(10), diagnostics)).toEqual(['MissingOverride']);
  });
});
