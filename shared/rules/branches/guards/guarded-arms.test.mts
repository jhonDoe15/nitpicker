import { describe, expect, it } from 'vitest';
import {
  binary,
  call,
  free,
  local,
  member,
  node,
  num,
} from '../../conditions/test-support/flow-nodes.mts';
import { make, present } from '../../../near-duplicates/tree/nodes.mts';
import type { Arm } from '../arm-types.mts';
import { unguardedRuns } from './guarded-arms.mts';

const x = local('x');
const effect = call(member(x, 'push'), num('1'));

function arm(condition: Arm['condition'], start: number): Arm {
  return { condition, body: num('0'), start };
}

function startsOfRun(between: Arm['condition']): (number | undefined)[][] {
  const first = arm(binary('==', x, num('1')), 1);
  const last = arm(binary('==', x, num('3')), 3);
  const runs = unguardedRuns([first, arm(between, 2), last], [first, last]);
  return runs.map((run) => run.map(({ start }) => start));
}

describe('the arms with one body around another arm', () => {
  it('stay one run past a test of the same subject with another literal', () => {
    expect(startsOfRun(binary('==', x, num('2')))).toEqual([[1, 3]]);
  });

  it('stay one run past a comparison without operands, which reads nothing', () => {
    expect(startsOfRun(make('binary', [], { value: '==' }))).toEqual([[1, 3]]);
  });

  it('stay one run past a test of the same field with another literal', () => {
    const field = member(node('this'), 'x');
    const [first, last] = ['1', '3'].map((value) =>
      arm(binary('==', field, num(value)), Number(value)),
    );
    const between = arm(binary('==', field, num('2')), 2);
    const runs = unguardedRuns(
      [present(first), between, present(last)],
      [present(first), present(last)],
    );

    expect(runs.map((run) => run.map(({ start }) => start))).toEqual([[1, 3]]);
  });

  it.each([
    ['the same literal', binary('==', x, num('1'))],
    ['a value that is no literal', binary('==', x, free('limit'))],
    ['a call that may write', effect],
    ['a computed value', binary('==', binary('+', x, num('1')), num('2'))],
  ])('are split by a test with %s', (_name, between) => {
    expect(startsOfRun(between)).toEqual([]);
  });
});
