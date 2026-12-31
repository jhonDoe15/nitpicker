import { describe, expect, it } from 'vitest';
import { flowOf } from '../../test-support/flow-scope.mts';
import { binary, block, check, free, local, member, node } from '../../test-support/flow-nodes.mts';
import type { FlowNode } from '../../typed/decided-types.mts';
import { armFlow } from './arms.mts';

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

describe('an enum label without written text', () => {
  it('is named by its constant', () => {
    const flow = flowOf({ types: new Map([['c', 'Color']]), enums: new Set(['Color.RED']) });
    const label = node('member', { value: 'RED' }, free('Color'));
    const choice = node('statement', { value: 'switch' }, c, armOf(label, 3));

    const checked = armFlow(choice, [], flow).checks.map(({ condition }) => condition?.children[1]);

    expect(checked.map((side) => side?.text)).toEqual(['Color.RED']);
  });
});
