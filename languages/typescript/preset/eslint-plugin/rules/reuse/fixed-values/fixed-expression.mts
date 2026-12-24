import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../analysis/constant-resolution.mts';
import { nodeChildren } from '../../typed/node-views.mts';

type Scan = {
  readonly context: SourceContext;
  readonly root: TSESTree.Node;
  readonly zod: ReadonlySet<string>;
  readonly seen: Set<TSESTree.Node>;
};

const { DefinitionType } = TSESLint.Scope;

const FIXED_GLOBALS = new Set([
  'undefined',
  'NaN',
  'Infinity',
  'String',
  'Number',
  'Boolean',
  'BigInt',
  'Symbol',
  'Date',
  'RegExp',
  'Array',
  'Object',
  'Map',
  'Set',
  'Error',
  'File',
  'Blob',
  'URL',
]);
const CHANGING = new Set<string>([
  AST_NODE_TYPES.ThisExpression,
  AST_NODE_TYPES.Super,
  AST_NODE_TYPES.AwaitExpression,
  AST_NODE_TYPES.YieldExpression,
  AST_NODE_TYPES.NewExpression,
  AST_NODE_TYPES.AssignmentExpression,
  AST_NODE_TYPES.UpdateExpression,
  AST_NODE_TYPES.TaggedTemplateExpression,
  AST_NODE_TYPES.ImportExpression,
]);
const TYPE_WRAPPERS = new Set<string>([
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSNonNullExpression,
]);

function inside(root: TSESTree.Node, node: TSESTree.Node): boolean {
  return node.range[0] >= root.range[0] && node.range[1] <= root.range[1];
}

function isName(node: TSESTree.Identifier): boolean {
  const { parent } = node;
  if (parent.type === AST_NODE_TYPES.MemberExpression) {
    return parent.property === node && !parent.computed;
  }
  return (
    parent.type === AST_NODE_TYPES.Property &&
    parent.key === node &&
    parent.value !== node &&
    !parent.computed
  );
}

function chainStart(node: TSESTree.Node): TSESTree.Node {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return chainStart(node.callee);
  }
  return node.type === AST_NODE_TYPES.MemberExpression ? chainStart(node.object) : node;
}

function isSchemaRoot(scan: Scan, callee: TSESTree.Node): boolean {
  const start = chainStart(callee);
  if (start.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  if (scan.zod.has(start.name)) {
    return true;
  }
  const definition = findVariable(scan.context, start, start.name)?.defs.at(0);
  if (definition?.type !== DefinitionType.Variable || definition.parent.kind !== 'const') {
    return false;
  }
  const { init } = definition.node;
  if (init === null || scan.seen.has(init)) {
    return false;
  }
  scan.seen.add(init);
  return isSchemaRoot(scan, init);
}

function isFixedName(scan: Scan, node: TSESTree.Identifier): boolean {
  const variable = findVariable(scan.context, node, node.name);
  const definition = variable?.defs.at(0);
  if (definition === undefined) {
    return FIXED_GLOBALS.has(node.name);
  }
  if (inside(scan.root, definition.name) || definition.type === DefinitionType.ImportBinding) {
    return true;
  }
  const atTop = ['module', 'global'].includes(variable?.scope.type ?? '');
  if (!atTop) {
    return false;
  }
  return definition.type === DefinitionType.Variable
    ? definition.parent.kind === 'const'
    : definition.type === DefinitionType.FunctionName ||
        definition.type === DefinitionType.ClassName ||
        definition.type === DefinitionType.TSEnumName;
}

function isDeferred(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionExpression
  );
}

function visit(scan: Scan, node: TSESTree.Node, deferred: boolean): boolean {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return isName(node) || isFixedName(scan, node);
  }
  if (node.type.startsWith('TS') && !TYPE_WRAPPERS.has(node.type)) {
    return true;
  }
  if (!deferred && CHANGING.has(node.type)) {
    return false;
  }
  if (
    !deferred &&
    node.type === AST_NODE_TYPES.CallExpression &&
    !isSchemaRoot(scan, node.callee)
  ) {
    return false;
  }
  if (node.type === AST_NODE_TYPES.ThisExpression) {
    return false;
  }
  const later = deferred || isDeferred(node);
  return nodeChildren(node).every((child) => visit(scan, child, later));
}

export function isFixedSchema(
  context: SourceContext,
  root: TSESTree.Node,
  zod: ReadonlySet<string>,
): boolean {
  return visit({ context, root, zod, seen: new Set() }, root, false);
}
