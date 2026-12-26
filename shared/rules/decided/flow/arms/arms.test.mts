import { describe, expect, it } from 'vitest';
import { decidedConditions } from '../../decided.mts';
import { flowOf } from '../../test-support/flow-scope.mts';
import {
  binary,
  block,
  check,
  free,
  functionOf,
  local,
  member,
  node,
  NONE,
  num,
} from '../../test-support/flow-nodes.mts';
import type { FlowNode } from '../../typed/decided-types.mts';
import { armFlow } from './arms.mts';

const JAVA = {
  looseBooleans: false,
  unbounded: false,
  kotlin: false,
  references: false,
  go: false,
  remainders: false,
  slipsOnly: false,
} as const;

const c = local('c');
const red = member(free('Color'), 'RED');

function armOf(label: FlowNode, start: number): FlowNode {
  const body = block(check(binary('==', c, red), start), node('break'));
  return node(
    'statement',
    { value: 'case', start },
    node('statement', { value: 'label' }, label),
    body,
  );
}

function decided(subject: FlowNode, ...labels: FlowNode[]): string[] {
  const arms = labels.map((label, index) => armOf(label, index + 3));
  const choice = node('statement', { value: 'switch', start: 2 }, subject, ...arms);
  const type = node('parameter', {}, node('type', { value: 'Color' }), c);
  const tree = node('function', {}, NONE, node('parameters', {}, type), block(choice));
  return decidedConditions(tree, JAVA).map(({ verdict, reason }) => `${verdict}: ${reason}`);
}

describe('the constants an enum switch names', () => {
  it('reads a bare constant of the subject type', () => {
    expect(decided(c, free('RED'))).toEqual([
      'true: it is in the `case RED` arm of the `switch` on line 2',
    ]);
  });

  it('reads a qualified constant and passes over one of another owner', () => {
    expect(decided(c, member(free('Color'), 'RED'), member(free('Other'), 'RED'))).toEqual([
      'true: it is in the `case Color.RED` arm of the `switch` on line 2',
    ]);
  });

  it('knows no type for a subject that is no plain name', () => {
    const field = member(node('this', { text: 'this' }), 'c');

    expect(decided(field, free('RED'))).toEqual([]);
  });
});

describe('an enum label without written text', () => {
  it('is named by its constant', () => {
    const flow = flowOf({ types: new Map([['c', 'Color']]), enums: new Set(['Color.RED']) });
    const label = node('member', { value: 'RED' }, free('Color'));
    const choice = node('statement', { value: 'switch' }, c, armOf(label, 3));

    const checked = armFlow(choice, [], flow).checks.map(({ condition }) => condition?.children[1]);

    expect(checked.map((side) => side?.text)).toEqual(['Color.RED']);
  });
});

describe('the arms of a `switch` without a subject', () => {
  it('learns nothing from a label it cannot read', () => {
    const opaque = node('expression', { value: 'spread: x', text: '...x' });
    const test = binary('>', local('x'), num('1'));
    const arm = (label: FlowNode, ...body: FlowNode[]) =>
      node(
        'statement',
        { value: 'case' },
        node('statement', { value: 'label' }, label),
        block(...body),
      );
    const choice = node(
      'statement',
      { value: 'switch' },
      NONE,
      arm(opaque),
      arm(test, check(test, 5)),
    );

    expect(decidedConditions(functionOf(choice), JAVA).map(({ verdict }) => verdict)).toEqual([
      'true',
    ]);
  });
});
