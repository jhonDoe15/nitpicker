import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  resolveConstant,
  stringValue,
  type SourceContext,
} from '../../../analysis/constant-resolution.mts';
import { importedCalleeName, type ModuleBindings } from '../../../analysis/subprocess-calls.mts';
import { nameOf, type SourceCode } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { unwrapOf } from '../../../typed/syntax-views.mts';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';

type Node = TSESTree.Node;
type PrefixScope = { readonly context: SourceContext; readonly pathModule: ModuleBindings };

const SEPARATORS: ReadonlySet<string | undefined> = new Set(['/', '\\']);

export const CONTAINMENT_WRAPPERS = [
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.ChainExpression,
];

function isSeparator(scope: PrefixScope, node: Node): boolean {
  return importedCalleeName(node, scope.pathModule) === 'sep' || SEPARATORS.has(stringValue(node));
}

function templateBase(scope: PrefixScope, resolved: TSESTree.TemplateLiteral): Node | undefined {
  const [base, separator, ...others] = resolved.expressions;
  const [before, ...after] = resolved.quasis.map(({ value }) => value.cooked);
  const text = after.join('');
  const separated =
    separator === undefined ? SEPARATORS.has(text) : text === '' && isSeparator(scope, separator);
  return before === '' && separated && others.length === 0 ? base : undefined;
}

export function baseOf(scope: PrefixScope, prefix: Node): Node | undefined {
  const resolved = resolveConstant(scope.context, unwrapOf(prefix, CONTAINMENT_WRAPPERS));
  if (resolved.type === AST_NODE_TYPES.BinaryExpression) {
    return resolved.operator === '+' && isSeparator(scope, resolved.right)
      ? resolved.left
      : undefined;
  }
  return resolved.type === AST_NODE_TYPES.TemplateLiteral
    ? templateBase(scope, resolved)
    : undefined;
}

function ownerOf(node: Node): Node | undefined {
  return node.type === AST_NODE_TYPES.MemberExpression && !node.computed
    ? unwrapOf(node.object, CONTAINMENT_WRAPPERS)
    : undefined;
}

function keyOf(property: Node): string | undefined {
  const name = nameOf(property);
  return property.type === AST_NODE_TYPES.PrivateIdentifier ? `#${String(name)}` : name;
}

function memberNames(node: Node): { readonly name: string; readonly root: Node } {
  const start = unwrapOf(node, CONTAINMENT_WRAPPERS);
  const steps = chainOf<Node>(start, ownerOf);
  const names = steps.map((step) =>
    step.type === AST_NODE_TYPES.MemberExpression && !step.computed ? keyOf(step.property) : '',
  );
  return { name: names.join('.'), root: lastOf(steps, start) };
}

export function isSameBase(sourceCode: SourceCode, left: Node, right: Node): boolean {
  const [one, other] = [memberNames(left), memberNames(right)];
  if (one.name !== other.name) {
    return false;
  }
  if (
    one.root.type !== AST_NODE_TYPES.Identifier ||
    other.root.type !== AST_NODE_TYPES.Identifier
  ) {
    return one.root.type === AST_NODE_TYPES.ThisExpression && other.root.type === one.root.type;
  }
  return (
    one.root.name === other.root.name &&
    variableNamed(sourceCode, one.root) === variableNamed(sourceCode, other.root)
  );
}
