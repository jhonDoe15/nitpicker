import { categoryOf, make, placed, present } from '../../tree/nodes.mts';
import { textOf } from '../../../values/readers.mts';
import type { TreeNode } from '../../tree/tree-types.mts';

export type Predicate = { readonly name: TreeNode; readonly value: TreeNode };
type Reference = { readonly owner: string; readonly method: string };
type StaticCall = { readonly owner: TreeNode; readonly method: string | undefined };

export const EXPRESSION_KIND = 'expression';

const REFERENCE = /^(?:method_reference|reference):(?<owner>[\w.]+)::(?<method>\w+)$/u;
const IMPLICIT_PARAMETER = 'it';

function returnedValue(body: TreeNode): TreeNode | undefined {
  if (categoryOf(body) === EXPRESSION_KIND) {
    return body;
  }
  const [only] = body.children;
  return body.children.length === 1 && only?.kind === 'return' ? only.children[0] : undefined;
}

export function implicitParameter(): TreeNode {
  return make('name', [], {
    binding: 'bound',
    value: IMPLICIT_PARAMETER,
    text: IMPLICIT_PARAMETER,
  });
}

function referenceParts(node: TreeNode): Reference | undefined {
  const groups = REFERENCE.exec(node.value ?? '')?.groups;
  return groups === undefined
    ? undefined
    : { owner: textOf(groups['owner']), method: textOf(groups['method']) };
}

function referencePredicate(node: TreeNode): Predicate | undefined {
  const parts = referenceParts(node);
  if (parts === undefined) {
    return undefined;
  }
  const name = implicitParameter();
  const owner = make('name', [], { binding: 'free', value: parts.owner, text: parts.owner });
  const callee = make('member', [owner], { value: parts.method });
  return { name, value: make('call', [callee, name]) };
}

function lambdaPredicate(lambda: TreeNode): Predicate | undefined {
  const [parameters, body] = lambda.children;
  const value = returnedValue(present(body));
  const list = present(parameters);
  if (value === undefined || list.children.length > 1) {
    return undefined;
  }
  const [parameter] = list.children;
  return {
    name: parameter === undefined ? implicitParameter() : present(parameter.children[1]),
    value,
  };
}

export function predicateOf(lambda: TreeNode | undefined): Predicate | undefined {
  if (lambda?.kind === EXPRESSION_KIND) {
    return referencePredicate(lambda);
  }
  return lambda?.kind === 'lambda' && lambda.value === undefined
    ? lambdaPredicate(lambda)
    : undefined;
}

function isFreeName(node: TreeNode | undefined): node is TreeNode {
  return node?.kind === 'name' && node.binding === 'free';
}

export function freeCallName(callee: TreeNode | undefined): string | undefined {
  return isFreeName(callee) ? callee.value : undefined;
}

function isPassedOn(argument: TreeNode | undefined, parameter: TreeNode): boolean {
  return (
    argument?.kind === 'name' && argument.binding === 'bound' && argument.value === parameter.value
  );
}

function forwardedStaticCall({ name, value }: Predicate): StaticCall | undefined {
  if (value.kind !== 'call' || value.children.length !== 2) {
    return undefined;
  }
  const [callee, argument] = value.children;
  const owner = present(callee).children[0];
  return callee?.kind === 'member' && isFreeName(owner) && isPassedOn(argument, name)
    ? { owner, method: callee.value }
    : undefined;
}

function referenceName(owner: TreeNode): string | undefined {
  return owner.text ?? owner.value;
}

export function asReference(node: TreeNode): TreeNode | undefined {
  const predicate = predicateOf(node);
  const call = predicate === undefined ? undefined : forwardedStaticCall(predicate);
  return call === undefined
    ? undefined
    : make(EXPRESSION_KIND, [], {
        value: `reference:${String(referenceName(call.owner))}::${String(call.method)}`,
        ...(node.text === undefined ? {} : { text: node.text }),
        ...placed(node.start, node.end),
      });
}

export function sameReference(node: TreeNode): TreeNode | undefined {
  const parts = node.kind === EXPRESSION_KIND ? referenceParts(node) : undefined;
  return parts === undefined || node.value?.startsWith('reference:') === true
    ? undefined
    : { ...node, value: `reference:${parts.owner}::${parts.method}` };
}
