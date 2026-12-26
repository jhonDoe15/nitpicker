import type { Term } from './term-types.mts';

function pairOf(node: Term): [Term, Term] | undefined {
  const [first, second] = node.children;
  return first === undefined || second === undefined ? undefined : [first, second];
}

export function operatorPairOf(
  node: Term,
  operators: { has(operator: string | undefined): boolean },
): [Term, Term] | undefined {
  const operands = pairOf(node);
  return node.kind === 'binary' && operators.has(node.value) ? operands : undefined;
}

export { required } from '../../values/required.mts';
