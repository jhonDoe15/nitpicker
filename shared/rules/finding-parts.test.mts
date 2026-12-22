import { describe, expect, it } from 'vitest';
import { ruleFindingFactory } from './finding-parts.mts';

const FILE = 'src/a.ts';

function factory(excepted: readonly string[] = []) {
  return ruleFindingFactory(
    {
      analyzerName: 'demo',
      isExcepted: (_rule, ...candidates) => candidates.some((path) => excepted.includes(path)),
    },
    (rule) => rule === 'report-only',
  );
}

describe('ruleFindingFactory', () => {
  it('numbers a repeated identity and leaves the location out without a line', () => {
    const finding = factory();
    const input = { rule: 'demo-rule', path: FILE, identity: 'demo-rule:x', message: 'Fix it.' };

    expect(
      [finding(input), finding(input), finding({ ...input, line: 4, symbol: 'x' })].flatMap(
        (found) => found.map(({ identity, symbol, location }) => [identity, symbol, location]),
      ),
    ).toEqual([
      ['demo-rule:x', undefined, undefined],
      ['demo-rule:x#2', undefined, undefined],
      ['demo-rule:x#3', 'x', { line: 4 }],
    ]);
  });

  it('classifies a report-only rule as descriptive and leaves out an excepted path', () => {
    const finding = factory([FILE]);
    const input = {
      rule: 'report-only',
      path: 'src/b.ts',
      identity: 'report-only:b',
      message: 'm',
    };

    expect([
      finding(input).map(({ classification }) => classification),
      finding({ ...input, path: FILE }),
    ]).toEqual([['descriptive'], []]);
  });
});
