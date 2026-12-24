import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf as untypedAncestorsOf,
  constantInitializer as untypedConstantInitializer,
  contains as untypedContains,
  outermostWrapper as untypedOutermostWrapper,
  scopeChain as untypedScopeChain,
  variableNamed as untypedVariableNamed,
} from '../analysis/ancestry/ancestry.mts';
import { lastOf } from '../../../../../../shared/lists/lists.mts';
import {
  chainOf as untypedChainOf,
  depthFirst as untypedDepthFirst,
  foldTree as untypedFoldTree,
  objectChildren as untypedObjectChildren,
} from '../../../../../../shared/traversal.mts';

export type Ranged = { readonly range: readonly [number, number] };

export type SourceCode = Readonly<TSESLint.SourceCode>;
export type FileContext = { readonly sourceCode: SourceCode; readonly filename: string };
export type LibraryBinding = { readonly source: string; readonly name: string | undefined };

export function stringSourceBinding(
  binding: { readonly source: unknown; readonly name: string | undefined } | undefined,
): LibraryBinding | undefined {
  return typeof binding?.source === 'string'
    ? { source: binding.source, name: binding.name }
    : undefined;
}
export type VisitorKeys = SourceCode['visitorKeys'];

export type FoldSteps<Item, Context, Result> = {
  readonly expand: (node: Item, context: Context) => readonly (readonly [Item, Context])[];
  readonly combine: (node: Item, context: Context, results: Result[]) => Result;
};

export const chainOf: <Item>(
  start: Item | undefined,
  next: (current: Item) => Item | undefined,
) => Item[] = untypedChainOf;

export const depthFirst: <Item>(
  root: Item,
  children: (item: Item) => readonly Item[],
) => Iterable<Item> = untypedDepthFirst;

export const foldTree: <Item, Context, Result>(
  root: Item,
  context: Context,
  steps: FoldSteps<Item, Context, Result>,
) => Result = untypedFoldTree;

export const objectChildren: (node: unknown) => object[] = untypedObjectChildren;

export const ancestorsOf: (node: TSESTree.Node) => TSESTree.Node[] = untypedAncestorsOf;

export const contains: (outer: Ranged, inner: Ranged) => boolean = untypedContains;

export const outermostWrapper: (
  node: TSESTree.Node,
  wrapperTypes: ReadonlySet<string>,
) => TSESTree.Node = untypedOutermostWrapper;

export const scopeChain: (scope: TSESLint.Scope.Scope) => TSESLint.Scope.Scope[] =
  untypedScopeChain;

export const variableNamed: (
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier | TSESTree.JSXIdentifier,
) => TSESLint.Scope.Variable | undefined = untypedVariableNamed;

export const constantInitializer: (
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
) => TSESTree.Expression | undefined = untypedConstantInitializer;

export function isNode(value: unknown): value is TSESTree.Node {
  return (
    typeof value === 'object' && value !== null && 'type' in value && typeof value.type === 'string'
  );
}

export function nodeChildren(node: unknown): TSESTree.Node[] {
  return objectChildren(node).filter(isNode);
}

export function receiverOfChain(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return node.object;
  }
  return node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression
    ? node.callee.object
    : undefined;
}

export function childrenExcept(
  node: TSESTree.Node,
  skipped: (node: TSESTree.Node, key: string) => boolean,
): TSESTree.Node[] {
  return Object.entries(node)
    .filter(([key]) => key !== 'parent' && !skipped(node, key))
    .flatMap(([, value]): unknown[] => (Array.isArray(value) ? value : [value]))
    .filter(isNode);
}

export function nodesWithoutNested(
  root: TSESTree.Node,
  nested: ReadonlySet<string>,
  children: (node: TSESTree.Node) => readonly TSESTree.Node[],
): TSESTree.Node[] {
  return [
    ...depthFirst<TSESTree.Node>(root, (node) =>
      node !== root && nested.has(node.type) ? [] : children(node),
    ),
  ];
}

export function isIdentifierNamed(
  node: TSESTree.Node | undefined,
  name: string,
): node is TSESTree.Identifier {
  return node?.type === AST_NODE_TYPES.Identifier && node.name === name;
}

export function nameOf(node: unknown): string | undefined {
  return isNode(node) && 'name' in node && typeof node.name === 'string' ? node.name : undefined;
}

export function propertyName(node: TSESTree.MemberExpression): string | undefined {
  return node.computed ? undefined : nameOf(node.property);
}

export function requiredLiteral(
  init: TSESTree.Node | TSESTree.VariableDeclarator['init'] | undefined,
): TSESTree.Literal['value'] | undefined {
  if (
    init?.type !== AST_NODE_TYPES.CallExpression ||
    init.callee.type !== AST_NODE_TYPES.Identifier ||
    init.callee.name !== 'require'
  ) {
    return undefined;
  }
  const [first] = init.arguments;
  return first?.type === AST_NODE_TYPES.Literal ? first.value : undefined;
}

export function plainText(node: TSESTree.Node, sourceCode: SourceCode): string {
  return sourceCode.getText(node).replaceAll('?.', '.').replaceAll('!', '');
}

export function concatOperands(plain: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (plain.type === AST_NODE_TYPES.TemplateLiteral) {
    return plain.expressions;
  }
  if (plain.type === AST_NODE_TYPES.BinaryExpression) {
    return plain.operator === '+' ? [plain.left, plain.right] : [];
  }
  return undefined;
}

export function memberRoot(start: TSESTree.Node): TSESTree.Node {
  const chain = chainOf<TSESTree.Node>(start, (link) =>
    link.type === AST_NODE_TYPES.MemberExpression ? link.object : undefined,
  );
  return lastOf(chain, start);
}

export type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | TSESTree.FunctionDeclaration;

export function functionBinding(fn: TSESTree.Node): TSESTree.Identifier | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return fn.id ?? undefined;
  }
  const { parent } = fn;
  return parent?.type === AST_NODE_TYPES.VariableDeclarator &&
    parent.id.type === AST_NODE_TYPES.Identifier
    ? parent.id
    : undefined;
}

export function isTextLiteral(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string';
}

export function isPlainString(node: TSESTree.Node): boolean {
  return (
    isTextLiteral(node) ||
    (node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0)
  );
}

type SoleStatement = 'ReturnStatement' | 'ExpressionStatement';

function statementValue(
  only: TSESTree.Statement | undefined,
  statement: SoleStatement,
): TSESTree.Node | undefined {
  if (only?.type === AST_NODE_TYPES.ReturnStatement && statement === 'ReturnStatement') {
    return only.argument ?? undefined;
  }
  if (only?.type === AST_NODE_TYPES.ExpressionStatement && statement === 'ExpressionStatement') {
    return only.expression;
  }
  return undefined;
}

export function soleBodyValue(
  fn: TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression,
  statement: SoleStatement,
): TSESTree.Node | undefined {
  const { body } = fn;
  if (body.type !== AST_NODE_TYPES.BlockStatement) {
    return body;
  }
  return body.body.length === 1 ? statementValue(body.body[0], statement) : undefined;
}

export function compositeOperands(value: TSESTree.Node): TSESTree.Node[] | undefined {
  if (value.type === AST_NODE_TYPES.TemplateLiteral) {
    return value.expressions;
  }
  return value.type === AST_NODE_TYPES.BinaryExpression ? [value.left, value.right] : undefined;
}

export function nameText(node: TSESTree.Identifier | TSESTree.StringLiteral): string {
  return node.type === AST_NODE_TYPES.Identifier ? node.name : node.value;
}

export function unwrapAwait(node: TSESTree.Node | undefined): TSESTree.Node | undefined {
  return node?.type === AST_NODE_TYPES.AwaitExpression ? node.argument : node;
}

export function valueIdentifiersIn(
  root: TSESTree.Node,
  children: (node: TSESTree.Node) => readonly TSESTree.Node[],
): TSESTree.Identifier[] {
  return [...depthFirst<TSESTree.Node>(root, children)].filter(
    (node): node is TSESTree.Identifier =>
      node.type === AST_NODE_TYPES.Identifier &&
      !(
        node.parent.type === AST_NODE_TYPES.MemberExpression &&
        node.parent.property === node &&
        !node.parent.computed
      ),
  );
}

export function blockTail(statement: TSESTree.Node): TSESTree.Node | undefined {
  return chainOf<TSESTree.Node>(statement, (link) =>
    link.type === AST_NODE_TYPES.BlockStatement ? link.body.at(-1) : undefined,
  ).at(-1);
}

export function isImport(statement: TSESTree.Node): boolean {
  return statement.type === AST_NODE_TYPES.ImportDeclaration;
}

export function identifierName(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.Identifier ? node.name : undefined;
}

export function isUndeclared(sourceCode: SourceCode, node: TSESTree.Identifier): boolean {
  return (variableNamed(sourceCode, node)?.defs.length ?? 0) === 0;
}

export function isWrittenTo(member: TSESTree.Node): boolean {
  const { parent } = member;
  return (
    (parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === member) ||
    parent?.type === AST_NODE_TYPES.UpdateExpression ||
    (parent?.type === AST_NODE_TYPES.UnaryExpression && parent.operator === 'delete')
  );
}

export function isFirstArgumentOfMethod(node: TSESTree.Node, method: string): boolean {
  const call = node.parent;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[0] === node &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    identifierName(call.callee.property) === method
  );
}

export function staticMethod(
  call: TSESTree.CallExpression,
): { readonly name: string; readonly receiver: TSESTree.Node } | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier
    ? { name: callee.property.name, receiver: callee.object }
    : undefined;
}
