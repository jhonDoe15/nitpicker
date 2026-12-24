import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { isProcessMember } from '../process-members.mts';

function property(options: readonly TSESTree.Property[], name: string): TSESTree.Node | undefined {
  for (const entry of options) {
    const key =
      nameOf(entry.key) ??
      (entry.key.type === AST_NODE_TYPES.Literal ? entry.key.value : undefined);
    if (key === name) {
      return entry.value;
    }
  }
  return undefined;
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

function extendsEnvironment(options: readonly TSESTree.Property[], execa: boolean): boolean {
  const extend = property(options, 'extendEnv');
  return execa && !(extend?.type === AST_NODE_TYPES.Literal && extend.value === false);
}

function spreadsEnvironment(environment: TSESTree.ObjectExpression): boolean {
  return environment.properties.some(
    (entry) =>
      entry.type === AST_NODE_TYPES.SpreadElement && isProcessMember(entry.argument, 'env'),
  );
}

function inherits(
  options: readonly TSESTree.Property[],
  execa: boolean,
  resolve: Resolve,
): boolean {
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
    (extendsEnvironment(options, execa) || spreadsEnvironment(environment))
  );
}

export function environmentOf(options: TSESTree.Node | undefined): TSESTree.Node | undefined {
  return options?.type === AST_NODE_TYPES.ObjectExpression
    ? property(
        options.properties.filter((entry) => entry.type === AST_NODE_TYPES.Property),
        'env',
      )
    : undefined;
}

export function movesWithInheritedEnvironment(
  options: TSESTree.ObjectExpression,
  {
    moved,
    execa,
    resolve,
  }: { readonly moved: boolean; readonly execa: boolean; readonly resolve: Resolve },
): boolean {
  const entries = options.properties.filter((entry) => entry.type === AST_NODE_TYPES.Property);
  if (entries.length < options.properties.length) {
    return false;
  }
  const folder = resolve(property(entries, 'cwd'));
  return (
    (moved || (folder !== undefined && !isCurrentFolder(folder))) &&
    inherits(entries, execa, resolve)
  );
}
