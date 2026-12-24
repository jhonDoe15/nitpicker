import {
  NONE,
  categoryOf,
  isOneOf,
  make,
  negationOf,
  placed,
  present,
  rebuild,
} from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import {
  EXPRESSION_KIND,
  freeCallName,
  implicitParameter,
  predicateOf,
} from './library/references.mts';
import type { Predicate } from './library/references.mts';

type LoopPredicate = {
  readonly name: TreeNode;
  readonly iterable: TreeNode;
  readonly condition: TreeNode;
  readonly found: string;
};

const MATCHES = new Map([
  ['anyMatch', 'any'],
  ['some', 'any'],
  ['any', 'any'],
  ['allMatch', 'all'],
  ['every', 'all'],
  ['all', 'all'],
  ['noneMatch', 'none'],
  ['none', 'none'],
]);
const STREAM = new Set(['stream']);
const CHARACTER_VIEWS = new Set(['chars', 'toCharArray']);
const GENERATORS = new Set(['generator', 'list-comprehension']);
const LOGICAL = new Set(['&&', '||']);

function isBooleanLiteral(node: TreeNode | undefined, value: string): boolean {
  return node?.kind === 'literal' && node.literal === 'boolean' && node.value === value;
}

function negated(node: TreeNode): TreeNode {
  if (node.kind === 'unary' && node.value === '!') {
    return present(node.children[0]);
  }
  return make('unary', [node], { value: '!' });
}

function isMember(node: TreeNode | undefined, names: ReadonlySet<string>): node is TreeNode {
  return node?.kind === 'member' && isOneOf(names, node.value);
}

function iterableOf(receiver: TreeNode): TreeNode {
  if (receiver.kind !== 'call') {
    return receiver;
  }
  const [callee, ...rest] = receiver.children;
  if (isMember(callee, STREAM) && rest.length === 0) {
    return present(callee.children[0]);
  }
  if (isMember(callee, STREAM) && rest.length === 1) {
    return present(rest[0]);
  }
  if (isMember(callee, CHARACTER_VIEWS) && rest.length === 0) {
    return make(EXPRESSION_KIND, [present(callee.children[0])], { value: 'characters' });
  }
  return receiver;
}

function lambdaOf(name: TreeNode, value: TreeNode): TreeNode {
  const parameter = make('parameter', [NONE, name]);
  return make('lambda', [
    make('parameters', [parameter]),
    make('block', [make('return', [value])]),
  ]);
}

function asCondition(root: TreeNode): TreeNode {
  return rebuild(root, (node, children) =>
    node.kind === 'binary' && isOneOf(LOGICAL, node.value)
      ? { ...node, commutes: true, children }
      : { ...node, children },
  );
}

function anyOf(iterable: TreeNode, { name, value }: Predicate): TreeNode {
  const lambda = lambdaOf(name, asCondition(value));
  return make(EXPRESSION_KIND, [iterableOf(iterable), lambda], { value: 'any' });
}

function matchOf(kind: string, iterable: TreeNode, predicate: Predicate): TreeNode {
  if (kind === 'any') {
    return anyOf(iterable, predicate);
  }
  const value = kind === 'all' ? negated(predicate.value) : predicate.value;
  return negated(anyOf(iterable, { ...predicate, value }));
}

function generatorMatch(kind: string, generator: TreeNode | undefined): TreeNode | undefined {
  if (generator?.kind !== EXPRESSION_KIND || !isOneOf(GENERATORS, generator.value)) {
    return undefined;
  }
  const [element, ...loops] = generator.children;
  if (loops.length !== 1) {
    return undefined;
  }
  const [name, iterable, ...filters] = present(loops[0]).children;
  const tested = kind === 'all' ? negated(present(element)) : present(element);
  const value = [...filters, tested].reduce((left, right) =>
    make('binary', [left, right], { value: '&&' }),
  );
  return kind === 'all'
    ? negated(anyOf(present(iterable), { name: present(name), value }))
    : matchOf(kind, present(iterable), { name: present(name), value });
}

function builtinKind(callee: TreeNode | undefined): string | undefined {
  const name = freeCallName(callee);
  return name === undefined ? undefined : MATCHES.get(name);
}

function methodKind(callee: TreeNode | undefined): string | undefined {
  return callee?.kind === 'member' && callee.value !== undefined
    ? MATCHES.get(callee.value)
    : undefined;
}

function methodMatch(
  callee: TreeNode | undefined,
  rest: readonly TreeNode[],
): TreeNode | undefined {
  const kind = methodKind(callee);
  const predicate = rest.length === 1 ? predicateOf(rest[0]) : undefined;
  return kind === undefined || predicate === undefined
    ? undefined
    : matchOf(kind, present(present(callee).children[0]), predicate);
}

export function libraryMatch(node: TreeNode): TreeNode | undefined {
  if (node.kind !== 'call') {
    return undefined;
  }
  const [callee, ...rest] = node.children;
  const builtin = builtinKind(callee);
  return builtin !== undefined && rest.length === 1
    ? generatorMatch(builtin, rest[0])
    : methodMatch(callee, rest);
}

function soleGuard(body: TreeNode): TreeNode | undefined {
  const [only] = body.children;
  return body.children.length === 1 &&
    only?.kind === 'if' &&
    present(only.children[2]).kind === 'none'
    ? only
    : undefined;
}

function returnedBoolean(body: TreeNode): string | undefined {
  const [jump] = body.children;
  const returned = body.children.length === 1 && jump?.kind === 'return' ? jump.children[0] : NONE;
  return ['true', 'false'].find((value) => isBooleanLiteral(returned, value));
}

function loopPredicate(loop: TreeNode): LoopPredicate | undefined {
  const [, name, iterable, body] = loop.children;
  const guard = soleGuard(present(body));
  if (guard === undefined) {
    return undefined;
  }
  const [condition, then] = guard.children;
  const found = returnedBoolean(present(then));
  return found === undefined
    ? undefined
    : {
        name: present(name),
        iterable: present(iterable),
        condition: present(condition),
        found,
      };
}

function returnedBy(statement: TreeNode | undefined): TreeNode | undefined {
  return statement?.kind === 'return' ? statement.children[0] : undefined;
}

export function loopMatch(
  loop: TreeNode | undefined,
  next: TreeNode | undefined,
): TreeNode | undefined {
  const predicate = loop?.kind === 'foreach' ? loopPredicate(loop) : undefined;
  const fallback = returnedBy(next);
  if (predicate === undefined || !isBooleanLiteral(fallback, String(predicate.found !== 'true'))) {
    return undefined;
  }
  const { name, iterable, condition, found } = predicate;
  const match = anyOf(iterable, { name, value: condition });
  return make(
    'return',
    [found === 'true' ? match : negated(match)],
    placed(loop?.start, next?.end),
  );
}

export function collapsedNegation(node: TreeNode): TreeNode | undefined {
  const inner = negationOf(node);
  const match = inner === undefined ? undefined : negationOf(inner);
  return match?.kind === EXPRESSION_KIND && match.value === 'any' ? match : undefined;
}
