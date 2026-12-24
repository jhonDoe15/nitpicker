import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../test-support/temp-projects.mts';
import { sameSides, seededClones } from '../clone-pairs/test-support/seeded-clones.mts';
import { renamedClones, renamedFindings, withoutRenamedCopies } from './findings.mts';
import { present } from '../near-duplicates/tree/nodes.mts';
import { isRepeatingShape } from './repetition.mts';

const project = useTempProjects('nitpicker-renamed-findings-');

const CODE = Array.from({ length: 8 }, (_, index) => `total = total + step(${String(index)})`).join(
  '\n',
);
const clone = (overrides: Readonly<Record<string, unknown>> = {}): Record<string, unknown> => ({
  first: { file: 'a.py', line: 1 },
  second: { file: 'b.py', line: 1 },
  fragment: '_ = _ + _ ( 0 )\n',
  lines: 8,
  tokens: 120,
  ...overrides,
});

describe('clones found in normalized sources', () => {
  it('keeps real code, orders the two sides by path and strips the fragment of spaces', () => {
    const root = project({ 'a.py': CODE, 'b.py': CODE });

    const [found] = renamedClones(
      [clone({ first: { file: 'b.py', line: 1 }, second: { file: 'a.py', line: 1 } })],
      { projectRoot: root, syntax: 'python' },
    );

    const first = present(found);
    expect([first.first.file, first.second.file, first.fragment, first.original]).toEqual([
      'a.py',
      'b.py',
      '_=_+_(0)',
      CODE,
    ]);
  });

  it('drops a clone that overlaps its own copy', () => {
    const root = project({ 'a.py': CODE });

    expect(
      renamedClones([clone({ second: { file: 'a.py', line: 5 } })], {
        projectRoot: root,
        syntax: 'python',
      }),
    ).toEqual([]);
  });

  it('keeps two copies in one file that do not overlap', () => {
    const root = project({ 'a.py': `${CODE}\n${CODE}` });

    expect(
      renamedClones([clone({ second: { file: 'a.py', line: 9 } })], {
        projectRoot: root,
        syntax: 'python',
      }),
    ).toHaveLength(1);
  });

  it('drops a clone of declarations only', () => {
    const fields = Array.from(
      { length: 8 },
      (_, index) => `    field${String(index)}: str = ""`,
    ).join('\n');
    const root = project({ 'a.py': fields, 'b.py': fields });

    expect(renamedClones([clone()], { projectRoot: root, syntax: 'python' })).toEqual([]);
  });
});

describe('plain clones next to renamed ones', () => {
  const renamed = [
    clone({ first: { file: 'a.py', line: 10 }, second: { file: 'b.py', line: 20 } }),
  ];

  it('drops a plain clone that covers the same two ranges, whichever side is first', () => {
    const plain = [
      clone({ first: { file: 'a.py', line: 12 }, second: { file: 'b.py', line: 18 } }),
      clone({ first: { file: 'b.py', line: 22 }, second: { file: 'a.py', line: 14 } }),
    ];

    expect(withoutRenamedCopies(plain, renamed)).toEqual([]);
  });

  it('keeps a plain clone in other files or other lines', () => {
    const plain = [
      clone({ first: { file: 'a.py', line: 40 }, second: { file: 'b.py', line: 20 } }),
      clone({ first: { file: 'a.py', line: 10 }, second: { file: 'c.py', line: 20 } }),
    ];

    expect(withoutRenamedCopies(plain, renamed)).toEqual(plain);
  });
});

describe('findings for renamed clones', () => {
  it('are a duplicate-clone finding and its size metrics, with an identity of their own', () => {
    const findings = renamedFindings([clone()], 'duplicates');

    expect(findings).toEqual([
      {
        tool: 'duplicates',
        rule: 'duplicate-clone',
        path: 'a.py',
        identity: 'renamed:pair:a.py|b.py:fragment:7bdf085b864988493169ca59:occurrence:1',
        message:
          'This code repeats b.py:1 (8 lines). Keep one copy and call it from both places. If the repetition is intended, add a.py or b.py to "exclude" in nitpicker.config.json.',
        classification: 'enforceable',
        location: { line: 1 },
        ratchet: {
          key: 'pair:a.py|b.py:clone',
          value: 120,
          divisible: true,
          mustKeepUnchangedLines: [
            { path: 'a.py', startLine: 1, endLine: 8 },
            { path: 'b.py', startLine: 1, endLine: 8 },
          ],
        },
      },
      {
        tool: 'duplicates',
        rule: 'duplicate-clone-size',
        path: 'a.py',
        identity: 'renamed:pair:a.py|b.py:occurrence:1:lines',
        message: 'Duplicate with b.py',
        classification: 'descriptive',
        metric: { name: 'lines', value: 8 },
        location: { line: 1 },
      },
      {
        tool: 'duplicates',
        rule: 'duplicate-clone-size',
        path: 'a.py',
        identity: 'renamed:pair:a.py|b.py:occurrence:1:tokens',
        message: 'Duplicate with b.py',
        classification: 'descriptive',
        metric: { name: 'tokens', value: 120 },
        location: { line: 1 },
      },
    ]);
  });

  it('keep their identity when only the lines move', () => {
    const [moved] = renamedFindings([clone({ first: { file: 'a.py', line: 30 } })], 'duplicates');

    expect(present(moved).identity).toBe(
      present(renamedFindings([clone()], 'duplicates')[0]).identity,
    );
  });

  it('point two test files at a helper or a table', () => {
    const isTestFile = (file: string): boolean => file.startsWith('test/');
    const advice = { isTestFile, text: 'Fold the cases into one table.' };
    const clones = [
      clone({
        first: { file: 'test/a.test.ts', line: 1 },
        second: { file: 'test/b.test.ts', line: 1 },
      }),
      clone({ first: { file: 'src/a.ts', line: 1 }, second: { file: 'test/b.test.ts', line: 1 } }),
    ];

    const found = renamedFindings(clones, 'duplicates', advice).filter(
      ({ classification }) => classification === 'enforceable',
    );

    expect(found.map(({ message }) => message)).toEqual([
      'This code repeats test/b.test.ts:1 (8 lines). Fold the cases into one table. If the repetition is intended, add test/a.test.ts or test/b.test.ts to "exclude" in nitpicker.config.json.',
      'This code repeats test/b.test.ts:1 (8 lines). Keep one copy and call it from both places. If the repetition is intended, add src/a.ts or test/b.test.ts to "exclude" in nitpicker.config.json.',
    ]);
  });
});

describe('clones that only repeat one or two statements', () => {
  const repeated = (unit: string, count: number): string =>
    Array.from({ length: count }, () => unit).join('');

  it.each([
    ['a mapper call', `_(${repeated('_=_._,', 20)})`],
    ['an enum table', `fun_(_:_):_=when(_){${repeated('_._->""', 25)}}`],
    ['an if chain', `fun_(_:_):_{var_=0${repeated('if(_>0){_+=0}', 9)}return_}`],
    ['a pair of statements', `_(){${repeated('_._("",_=_);_._(0);', 8)}}`],
  ])('treats %s as a shape, not a copy', (_, fragment) => {
    expect(isRepeatingShape(fragment)).toBe(true);
  });

  it('treats logic that only partly repeats as a copy', () => {
    const logic =
      'fun_(_:_<_>,_:_):_{var_=0for(_in_){if(_._>0&&_._>0){_+=_._*_._*_}else if(_._<0)' +
      '{_-=_._(_._)*_._}if(_>0){_=_-0}}val_=_._(_*0.0)/0return if(_>0)_-0 else_._()}';

    expect(isRepeatingShape(logic)).toBe(false);
    expect(isRepeatingShape(`${logic}${repeated('_._(0);', 3)}`)).toBe(false);
  });

  it('drops a renamed clone of a repeated statement', () => {
    const lines = Array.from(
      { length: 20 },
      (_, index) => `    field${String(index)} = source.field${String(index)},`,
    );
    const root = project({ 'a.py': lines.join('\n'), 'b.py': lines.join('\n') });

    expect(
      renamedClones([clone({ fragment: repeated('_ = _._ ,\n', 20), lines: 20 })], {
        projectRoot: root,
        syntax: 'python',
      }),
    ).toEqual([]);
  });
});

describe('plain clones next to many renamed ones', () => {
  it('drops the same plain clones as comparing each with every renamed clone', () => {
    const plain = seededClones(2_000, 30, 17);
    const renamed = seededClones(2_000, 30, 19);
    const expected = plain.filter((clone) => !renamed.some((other) => sameSides(clone, other)));

    expect(expected.length).toBeLessThan(plain.length);
    expect(withoutRenamedCopies(plain, renamed)).toEqual(expected);
  });
});

describe('renamed clones without source text', () => {
  const clone = (file: string, line: number, other: string, fragment?: string) => ({
    first: { file, line },
    second: { file: other, line: 90 },
    lines: 3,
    ...(fragment === undefined ? {} : { fragment }),
  });

  it('orders by both files, then shape, then line, keeping unreadable clones', () => {
    const clones = [
      clone('b.ts', 1, 'c.ts'),
      clone('a.ts', 20, 'c.ts', 'x = y'),
      clone('a.ts', 1, 'd.ts', 'a = b'),
      clone('a.ts', 9, 'c.ts', 'a = b'),
      clone('a.ts', 2, 'c.ts', 'a = b'),
    ];

    const found = renamedClones(clones, { projectRoot: '/nowhere', syntax: 'typescript' });

    expect(
      found.map(({ first, second, original }) => [first.file, first.line, second.file, original]),
    ).toEqual([
      ['a.ts', 2, 'c.ts', ''],
      ['a.ts', 9, 'c.ts', ''],
      ['a.ts', 20, 'c.ts', ''],
      ['a.ts', 1, 'd.ts', ''],
      ['b.ts', 1, 'c.ts', ''],
    ]);
  });
});
