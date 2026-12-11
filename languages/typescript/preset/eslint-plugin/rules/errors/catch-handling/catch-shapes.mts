import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../lifecycles/scope/close-scopes.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';

const LOG_METHODS = new Set(['trace', 'debug', 'info', 'warn', 'error', 'fatal', 'log']);
const WRAPPER_TYPES = new Set<string>(TYPE_WRAPPERS);

export function propertyName(callee: TSESTree.MemberExpression): string | undefined {
  return !callee.computed && callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : undefined;
}

export function lastName(node: TSESTree.Node): string | undefined {
  const value = chainEnd(unwrapOf(node, TYPE_WRAPPERS), (current) =>
    current.type === AST_NODE_TYPES.CallExpression
      ? unwrapOf(current.callee, TYPE_WRAPPERS)
      : undefined,
  );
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
    parent.arguments.some((argument) => argument === child)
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
  let root = reference;
  const chain = [reference];
  for (const current of chain) {
    const parent = current.parent;
    const passesThrough =
      parent !== undefined &&
      (WRAPPER_TYPES.has(parent.type) ||
        (parent.type === AST_NODE_TYPES.MemberExpression && parent.object === current));
    if (passesThrough) {
      root = parent;
      chain.push(parent);
    }
  }
  return root;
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
      ancestor.arguments.some((argument) => argument === child)
    ) {
      return true;
    }
    chain.push([ancestor, ancestor.parent]);
  }
  return false;
}

export function isUse(reference: TSESTree.Node, handler: TSESTree.CatchClause): boolean {
  const root = chainEnd(valueRoot(reference), (current) =>
    current.parent !== undefined && formatterResult(current.parent, current)
      ? valueRoot(current.parent)
      : undefined,
  );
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
