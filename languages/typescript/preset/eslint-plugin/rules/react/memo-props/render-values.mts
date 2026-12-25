import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import {
  isCallback,
  isFunction,
  TYPE_WRAPPERS,
  unwrapOf,
  type FunctionNode,
  isEmptyList,
} from '../../typed/syntax-views.mts';
import { propBranches } from '../derived-values/fallbacks.mts';
import { freshValue } from '../module-values/fresh-values.mts';
import { functionLabel } from '../support/component-names.mts';
import { drawnItems } from '../../../../../../../shared/traversal.mts';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';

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

type Search = {
  readonly sourceCode: SourceCode;
  readonly renderFunctions: readonly FunctionNode[];
  readonly seen: Set<TSESLint.Scope.Variable>;
};

type Branch = { readonly node: TSESTree.Node; readonly alternative: boolean };
type Read = { readonly kind?: UnstableKind | undefined; readonly value?: TSESTree.Node };

function branchesOf(search: Search, value: TSESTree.Node): Branch[] {
  const nodes = propBranches(search.sourceCode, value);
  return nodes.map((node) => ({ node, alternative: nodes.length > 1 }));
}

function constInit(definition: TSESLint.Scope.Definition): TSESTree.Node | undefined {
  const isPlainConst =
    definition.type === DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier;
  return isPlainConst ? (definition.node.init ?? undefined) : undefined;
}

function readName(search: Search, name: TSESTree.Identifier): Read {
  const variable = variableNamed(search.sourceCode, name);
  if (variable === undefined || search.seen.has(variable)) {
    return {};
  }
  search.seen.add(variable);
  const [definition, ...others] = variable.defs;
  const owner = variable.scope.variableScope.block;
  if (
    definition === undefined ||
    others.length > 0 ||
    !search.renderFunctions.some((fn) => fn === owner)
  ) {
    return {};
  }
  if (definition.type === DefinitionType.FunctionName) {
    return { kind: FUNCTION };
  }
  const value = constInit(definition);
  return value === undefined ? {} : { value };
}

function valueKind(search: Search, value: TSESTree.Node): UnstableKind | undefined {
  const kinds: UnstableKind[] = [];
  const pending = branchesOf(search, value).toReversed();
  for (const { node, alternative } of drawnItems(() => pending.pop())) {
    const read: Read =
      node.type === AST_NODE_TYPES.Identifier
        ? readName(search, node)
        : { kind: writtenKind(node) };
    if (read.value !== undefined) {
      appendAll(pending, branchesOf(search, read.value).toReversed());
    }
    if (read.kind !== undefined) {
      kinds.push(alternative && isEmptyList(node) ? 'emptyArray' : read.kind);
    }
  }
  return kinds.find((kind) => kind !== 'emptyArray') ?? kinds.at(0);
}

export function unstableKindOf(
  sourceCode: SourceCode,
  value: TSESTree.Node,
  renderFunctions: readonly FunctionNode[],
): UnstableKind | undefined {
  return valueKind({ sourceCode, renderFunctions, seen: new Set() }, value);
}
