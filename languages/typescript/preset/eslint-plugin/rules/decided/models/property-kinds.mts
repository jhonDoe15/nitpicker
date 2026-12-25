import {
  AST_NODE_TYPES,
  type ParserServicesWithTypeInformation,
  type TSESTree,
} from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import type { Term } from '../../../../../../../shared/logic/typed/term-types.mts';
import { ts } from '../../typed/typescript-views.mts';
import { inside } from '../syntax.mts';
import { foldTerm, term, withRange, rangeKey } from '../../../../../../../shared/logic/terms.mts';

function isCallee(node: TSESTree.Node): boolean {
  return node.parent?.type === AST_NODE_TYPES.CallExpression && node.parent.callee === node;
}

function nameNode(
  tsNode: TypeScript.PropertyAccessExpression | TypeScript.ElementAccessExpression,
): TypeScript.Node {
  return ts.isPropertyAccessExpression(tsNode) ? tsNode.name : tsNode.argumentExpression;
}

function isPlainProperty(
  node: TSESTree.MemberExpression,
  services: ParserServicesWithTypeInformation,
): boolean {
  const checker = services.program.getTypeChecker();
  const tsNode = services.esTreeNodeToTSNodeMap.get(node);
  const symbol = checker.getSymbolAtLocation(nameNode(tsNode));
  return (
    symbol !== undefined &&
    (symbol.flags & ts.SymbolFlags.Property) !== 0 &&
    (symbol.flags & ts.SymbolFlags.Accessor) === 0
  );
}

function isReadOfProperty(node: TSESTree.Node): node is TSESTree.MemberExpression {
  if (node.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const isNamed = !node.computed || node.property.type === AST_NODE_TYPES.Literal;
  return isNamed && !isCallee(node);
}

/** The member reads in `root` of a property that is not a plain data property by the type checker. */
export function unsteadyReads(
  root: TSESTree.Node,
  services: ParserServicesWithTypeInformation,
): TSESTree.MemberExpression[] {
  return [...inside(root)]
    .filter(isReadOfProperty)
    .filter((node) => !isPlainProperty(node, services));
}

/**
 * `built` with each member read of such a property a call of its own, which the solver takes as a
 * new value at every occurrence, because a getter or accessor may run code or change.
 */
export function withUnsteadyReads(built: Term, nodes: readonly TSESTree.Node[]): Term {
  const ranges = new Set(nodes.map((node) => rangeKey(node.range)));
  return foldTerm<Term>(built, (current, children) => {
    const rebuilt: Term = { ...current, children };
    const isRead = current.range !== undefined && ranges.has(rangeKey(current.range));
    const isUnsteady = current.kind === 'member' && isRead;
    return isUnsteady ? withRange(term('call', undefined, [rebuilt]), current.range) : rebuilt;
  });
}
