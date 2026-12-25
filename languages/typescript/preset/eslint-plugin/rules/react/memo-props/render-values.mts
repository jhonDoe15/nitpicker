import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf, variableNamed, type SourceCode } from '../../typed/node-views.mts';
import {
  isCallback,
  isFunction,
  TYPE_WRAPPERS,
  unwrapOf,
  type FunctionNode,
} from '../../typed/syntax-views.mts';
import { propBranches } from '../derived-values/fallbacks.mts';
import { freshValue } from '../stores/fresh-values.mts';
import { functionLabel } from '../support/component-names.mts';

export type UnstableKind = 'object' | 'array' | 'emptyArray' | 'function' | 'element';

const { DefinitionType } = TSESLint.Scope;
const FUNCTION = 'function';
const listMethods = new Set(['map', 'flatMap']);
const capitalized = /^[A-Z]/u;
const kindsByType: Readonly<Partial<Record<AST_NODE_TYPES, UnstableKind>>> = {
  [AST_NODE_TYPES.ObjectExpression]: 'object',
  [AST_NODE_TYPES.ArrayExpression]: 'array',
  [AST_NODE_TYPES.ArrowFunctionExpression]: FUNCTION,
  [AST_NODE_TYPES.FunctionExpression]: FUNCTION,
  [AST_NODE_TYPES.FunctionDeclaration]: FUNCTION,
  [AST_NODE_TYPES.JSXElement]: 'element',
  [AST_NODE_TYPES.JSXFragment]: 'element',
};

function isListCallback(fn: FunctionNode): boolean {
  const call = fn.parent;
  if (call.type !== AST_NODE_TYPES.CallExpression || !isCallback(fn)) {
    return false;
  }
  const callee = unwrapOf(call.callee, TYPE_WRAPPERS);
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.type !== AST_NODE_TYPES.Identifier
  ) {
    return false;
  }
  return receivesEachItem(call, callee, fn);
}

function receivesEachItem(
  call: TSESTree.CallExpression,
  { object, property }: TSESTree.MemberExpressionNonComputedName,
  fn: FunctionNode,
): boolean {
  const method = property.name;
  const isArrayFrom =
    method === 'from' &&
    object.type === AST_NODE_TYPES.Identifier &&
    object.name === 'Array' &&
    call.arguments[1] === fn;
  return isArrayFrom || (listMethods.has(method) && call.arguments[0] === fn);
}

export function renderFunctionsOf(node: TSESTree.Node): readonly FunctionNode[] {
  const chain: FunctionNode[] = [];
  for (const fn of ancestorsOf(node).filter(isFunction)) {
    chain.push(fn);
    if (!isListCallback(fn)) {
      const label = functionLabel(fn);
      return label !== undefined && capitalized.test(label) && !fn.async ? chain : [];
    }
  }
  return [];
}

function isBindCall(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    !node.callee.computed &&
    node.callee.property.type === AST_NODE_TYPES.Identifier &&
    node.callee.property.name === 'bind'
  );
}

function writtenKind(plain: TSESTree.Node): UnstableKind | undefined {
  if (isBindCall(plain)) {
    return FUNCTION;
  }
  if (plain.type === AST_NODE_TYPES.CallExpression) {
    return callKind(plain);
  }
  return kindsByType[plain.type];
}

function callKind(call: TSESTree.CallExpression): UnstableKind | undefined {
  const what = freshValue(call);
  if (what === undefined) {
    return undefined;
  }
  return what.startsWith('the new object') ? 'object' : 'array';
}

function isEmptyList(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.ArrayExpression && node.elements.length === 0;
}

type Search = {
  readonly sourceCode: SourceCode;
  readonly renderFunctions: readonly FunctionNode[];
  readonly seen: Set<TSESLint.Scope.Variable>;
};

function branchKind(search: Search, branch: TSESTree.Node): UnstableKind | undefined {
  return branch.type === AST_NODE_TYPES.Identifier
    ? definedKind(search, branch)
    : writtenKind(branch);
}

function valueKind(search: Search, value: TSESTree.Node): UnstableKind | undefined {
  const branches = propBranches(search.sourceCode, value);
  const kinds = branches.flatMap((branch) => {
    const kind = branchKind(search, branch);
    if (kind === undefined) {
      return [];
    }
    return [branches.length > 1 && isEmptyList(branch) ? 'emptyArray' : kind];
  });
  return kinds.find((kind) => kind !== 'emptyArray') ?? kinds.at(0);
}

function definedKind(search: Search, name: TSESTree.Identifier): UnstableKind | undefined {
  const variable = variableNamed(search.sourceCode, name);
  if (variable === undefined || search.seen.has(variable)) {
    return undefined;
  }
  search.seen.add(variable);
  const [definition, ...others] = variable.defs;
  const owner = variable.scope.variableScope.block;
  if (
    definition === undefined ||
    others.length > 0 ||
    !search.renderFunctions.some((fn) => fn === owner)
  ) {
    return undefined;
  }
  return definition.type === DefinitionType.FunctionName ? FUNCTION : constKind(search, definition);
}

function constKind(
  search: Search,
  definition: TSESLint.Scope.Definition,
): UnstableKind | undefined {
  const isPlainConst =
    definition.type === DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier;
  const init = isPlainConst ? definition.node.init : undefined;
  return init === undefined || init === null ? undefined : valueKind(search, init);
}

export function unstableKindOf(
  sourceCode: SourceCode,
  value: TSESTree.Node,
  renderFunctions: readonly FunctionNode[],
): UnstableKind | undefined {
  return valueKind({ sourceCode, renderFunctions, seen: new Set() }, value);
}
