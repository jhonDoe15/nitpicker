import { foldTree } from '../traversal.mts';
import type { Term } from './typed/term-types.mts';

const EQUALITY_FLIPS = new Map([
  ['==', '!='],
  ['!=', '=='],
  ['===', '!=='],
  ['!==', '==='],
]);

const STATEMENT_KINDS = new Set([
  'block',
  'if',
  'return',
  'throw',
  'break',
  'continue',
  'expression',
  'declaration',
  'statement',
]);

const COMPARISONS = new Set<string | undefined>(['<', '<=', '>', '>=']);

export function term(kind: string, value?: string, children: Term[] = []): Term {
  return { kind, value, children, range: undefined };
}

export function foldTerm<Result>(
  root: Term,
  combine: (node: Term, results: Result[]) => Result,
): Result {
  return foldTree(root, undefined, {
    expand: (node: Term) => node.children.map((child): [Term, undefined] => [child, undefined]),
    combine: (node: Term, _context: undefined, results: Result[]) => combine(node, results),
  });
}

export function key(root: Term): string {
  return foldTerm<string>(root, (node, children) => {
    const head =
      node.value === undefined ? node.kind : `${node.kind}:${JSON.stringify(node.value)}`;
    return children.length === 0 ? head : `(${head} ${children.join(' ')})`;
  });
}

export function isStatement(node: Term): boolean {
  return STATEMENT_KINDS.has(node.kind);
}

function isComparison(node: Term | undefined): boolean {
  return node?.kind === 'binary' && COMPARISONS.has(node.value);
}

function isEquality(node: Term | undefined): boolean {
  return node?.kind === 'binary' && node.value !== undefined && EQUALITY_FLIPS.has(node.value);
}

function isBooleanLiteral(node: Term): boolean {
  return node.kind === 'literal' && (node.value === 'true' || node.value === 'false');
}

function isNot(node: Term | undefined): boolean {
  return node?.kind === 'unary' && node.value === '!';
}

function isLogical(node: Term | undefined, operator: string | undefined): boolean {
  return node?.kind === 'logical' && node.value === operator;
}

export function isBooleanValued(root: Term): boolean {
  return foldTerm<boolean>(root, (node, children) => {
    if (node.boolean === true || isBooleanLiteral(node) || isNot(node)) {
      return true;
    }
    if (isComparison(node) || isEquality(node)) {
      return true;
    }
    if (isLogical(node, '&&') || isLogical(node, '||')) {
      return children.every(Boolean);
    }
    return node.kind === 'conditional' && children[1] === true && children[2] === true;
  });
}
