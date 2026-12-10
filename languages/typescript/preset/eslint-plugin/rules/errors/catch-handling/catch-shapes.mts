import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';

const LOG_METHODS = new Set(['trace', 'debug', 'info', 'warn', 'error', 'fatal', 'log']);
const BOUNDARIES = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.ClassDeclaration,
  AST_NODE_TYPES.ClassExpression,
]);
const TYPE_WRAPPERS = new Set<string>([
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.ChainExpression,
]);

type Wrapper =
  | TSESTree.TSAsExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.ChainExpression;

function isWrapper(node: TSESTree.Node): node is Wrapper {
  return TYPE_WRAPPERS.has(node.type);
}

export function isBoundary(node: TSESTree.Node): boolean {
  return BOUNDARIES.has(node.type);
}

export function inCatchScope(node: TSESTree.Node, handler: TSESTree.CatchClause): boolean {
  const chain = [node.parent];
  for (const ancestor of chain) {
    if (ancestor === undefined || ancestor === handler) {
      return ancestor === handler;
    }
    if (isBoundary(ancestor)) {
      return false;
    }
    chain.push(ancestor.parent);
  }
  return false;
}

export function unwrap(node: TSESTree.Node): TSESTree.Node {
  const chain = [node];
  for (const current of chain) {
    if (isWrapper(current)) {
      chain.push(current.expression);
    }
  }
  return chain.at(-1) ?? node;
}

export function propertyName(callee: TSESTree.MemberExpression): string | undefined {
  return !callee.computed && callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : undefined;
}

export function lastName(node: TSESTree.Node): string | undefined {
  let value = unwrap(node);
  while (value.type === AST_NODE_TYPES.CallExpression) {
    value = unwrap(value.callee);
  }
  if (value.type === AST_NODE_TYPES.Identifier) {
    return value.name;
  }
  return value.type === AST_NODE_TYPES.MemberExpression ? propertyName(value) : undefined;
}

function isLogger(receiver: TSESTree.Node): boolean {
  const name = lastName(receiver)?.toLowerCase();
  return name !== undefined && (name === 'console' || name.includes('log'));
}

export function logLevel(call: TSESTree.CallExpression): string | undefined {
  const callee = call.callee;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const name = propertyName(callee);
  const console = lastName(callee.object) === 'console';
  return name !== undefined && (console || (LOG_METHODS.has(name) && isLogger(callee.object)))
    ? name
    : undefined;
}

function formatterResult(parent: TSESTree.Node | undefined, child: TSESTree.Node): boolean {
  if (parent?.type === AST_NODE_TYPES.TemplateLiteral) {
    return true;
  }
  return (
    parent?.type === AST_NODE_TYPES.CallExpression &&
    parent.callee.type === AST_NODE_TYPES.Identifier &&
    parent.callee.name === 'String' &&
    parent.arguments.includes(child as TSESTree.CallExpressionArgument)
  );
}

function isVoided(node: TSESTree.Node): boolean {
  const parent = node.parent;
  return (
    parent?.type === AST_NODE_TYPES.ExpressionStatement ||
    (parent?.type === AST_NODE_TYPES.UnaryExpression && parent.operator === 'void')
  );
}

function valueRoot(reference: TSESTree.Node): TSESTree.Node {
  const chain = [reference];
  for (const current of chain) {
    const parent = current.parent;
    const passesThrough =
      parent !== undefined &&
      (TYPE_WRAPPERS.has(parent.type) ||
        (parent.type === AST_NODE_TYPES.MemberExpression && parent.object === current));
    if (passesThrough) {
      chain.push(parent);
    }
  }
  return chain.at(-1) ?? reference;
}

function insideLogArguments(root: TSESTree.Node, handler: TSESTree.CatchClause): boolean {
  const chain: [TSESTree.Node, TSESTree.Node | undefined][] = [[root, root.parent]];
  for (const [child, ancestor] of chain) {
    if (ancestor === undefined || ancestor === handler) {
      return false;
    }
    if (
      ancestor.type === AST_NODE_TYPES.CallExpression &&
      logLevel(ancestor) !== undefined &&
      ancestor.arguments.includes(child as TSESTree.CallExpressionArgument)
    ) {
      return true;
    }
    chain.push([ancestor, ancestor.parent]);
  }
  return false;
}

export function isUse(reference: TSESTree.Node, handler: TSESTree.CatchClause): boolean {
  let root = valueRoot(reference);
  while (root.parent !== undefined && formatterResult(root.parent, root)) {
    root = valueRoot(root.parent);
  }
  return !(isVoided(root) || insideLogArguments(root, handler));
}

export function caughtReferences(
  sourceCode: Readonly<TSESLint.SourceCode>,
  handler: TSESTree.CatchClause,
): TSESTree.Node[] {
  return sourceCode
    .getDeclaredVariables(handler)
    .flatMap((variable) => variable.references.map((reference) => reference.identifier));
}
