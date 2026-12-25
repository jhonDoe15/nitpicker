import { foldTerm } from '../terms.mts';
import type { Term } from '../typed/term-types.mts';

const OPERATIONS = new Set<string>(['binary', 'unary', 'cast', 'abs']);

export function hasVectorOperations(terms: readonly Term[]): boolean {
  return terms.some((root) =>
    foldTerm<boolean>(
      root,
      (node, children) =>
        (node.bits !== undefined && OPERATIONS.has(node.kind)) || children.some(Boolean),
    ),
  );
}

const EXACT_OPERATORS = new Set<string | undefined>(['+', '-', '*']);

export function hasExactArithmetic(terms: readonly Term[]): boolean {
  return terms.some((root) =>
    foldTerm<boolean>(
      root,
      (node, children) =>
        (node.bits === undefined &&
          (node.kind === 'binary' || node.kind === 'unary') &&
          EXACT_OPERATORS.has(node.value) &&
          node.children.some((child) => child.integer === true)) ||
        children.some(Boolean),
    ),
  );
}
