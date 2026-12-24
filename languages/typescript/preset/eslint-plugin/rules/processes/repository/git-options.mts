import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';

function property(object: TSESTree.ObjectExpression, name: string): TSESTree.Node | undefined {
  for (const entry of object.properties) {
    if (entry.type !== AST_NODE_TYPES.Property) {
      continue;
    }
    const key =
      nameOf(entry.key) ??
      (entry.key.type === AST_NODE_TYPES.Literal ? entry.key.value : undefined);
    if (key === name) {
      return entry.value;
    }
  }
  return undefined;
}

function isProcessMember(node: TSESTree.Node, member: string): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(node.object) === 'process' &&
    nameOf(node.property) === member
  );
}

function isUndefined(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined';
}

function isCurrentFolder(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.CallExpression && isProcessMember(node.callee, 'cwd')) ||
    (node.type === AST_NODE_TYPES.Literal && node.value === '.') ||
    isUndefined(node)
  );
}

type Resolve = (node: TSESTree.Node | undefined) => TSESTree.Node | undefined;

function inherits(options: TSESTree.ObjectExpression, execa: boolean, resolve: Resolve): boolean {
  const extend = property(options, 'extendEnv');
  const extends_ = execa && !(extend?.type === AST_NODE_TYPES.Literal && extend.value === false);
  const environment = resolve(property(options, 'env'));
  if (
    environment === undefined ||
    isProcessMember(environment, 'env') ||
    isUndefined(environment)
  ) {
    return true;
  }
  return (
    environment.type === AST_NODE_TYPES.ObjectExpression &&
    (extends_ ||
      environment.properties.some(
        (entry) =>
          entry.type === AST_NODE_TYPES.SpreadElement && isProcessMember(entry.argument, 'env'),
      ))
  );
}

export function movesWithInheritedEnvironment(
  options: TSESTree.ObjectExpression,
  {
    moved,
    execa,
    resolve,
  }: { readonly moved: boolean; readonly execa: boolean; readonly resolve: Resolve },
): boolean {
  if (options.properties.some((entry) => entry.type === AST_NODE_TYPES.SpreadElement)) {
    return false;
  }
  const folder = resolve(property(options, 'cwd'));
  return (
    (moved || (folder !== undefined && !isCurrentFolder(folder))) &&
    inherits(options, execa, resolve)
  );
}
