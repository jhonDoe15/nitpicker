import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../analysis/test-code-analysis.mts';
import {
  calleeNameOf,
  isFunction as isFunctionNode,
  type FunctionNode,
} from '../typed/syntax-views.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
import { nameOf, nodeChildren, nodesWithoutNested, type SourceCode } from '../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../analysis/ancestry/ancestry.mts';

export { calleeNameOf, isFunctionNode, type FunctionNode };
export type EffectCallback = (TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression) & {
  readonly parent: TSESTree.CallExpression;
};
type ImportBindingDefinition = TSESLint.Scope.Definitions.ImportBindingDefinition;

const FUNCTION_TYPES = new Set<string>([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);
const effectHooks = new Set(['useEffect', 'useLayoutEffect']);
const REACT_PACKAGE = 'react';
const REACT_NAMESPACE = 'React';

export function nodesOutsideNestedFunctions(root: TSESTree.Node): TSESTree.Node[] {
  return nodesWithoutNested(root, FUNCTION_TYPES, nodeChildren);
}

export function enclosingFunction(node: TSESTree.Node): FunctionNode | undefined {
  return ancestorsOf(node).find(isFunctionNode);
}

function importDefinition(
  variable: TSESLint.Scope.Variable | undefined,
): ImportBindingDefinition | undefined {
  const definition = variable?.defs.find(
    (each): each is ImportBindingDefinition =>
      each.type === TSESLint.Scope.DefinitionType.ImportBinding,
  );
  return definition?.parent.type === AST_NODE_TYPES.ImportDeclaration &&
    definition.parent.source.value === REACT_PACKAGE
    ? definition
    : undefined;
}

function namespaceName(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const variable = variableNamed(sourceCode, identifier);
  if (variable === undefined || variable.defs.length === 0) {
    return identifier.name === REACT_NAMESPACE;
  }
  const definition = importDefinition(variable);
  return definition !== undefined && definition.node.type !== AST_NODE_TYPES.ImportSpecifier;
}

export function hookName(sourceCode: SourceCode, callee: TSESTree.Node): string | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return directHookName(sourceCode, callee);
  }
  const isNamespaceMember =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    namespaceName(sourceCode, callee.object);
  return isNamespaceMember ? memberName(callee) : undefined;
}

function directHookName(sourceCode: SourceCode, callee: TSESTree.Identifier): string | undefined {
  const variable = variableNamed(sourceCode, callee);
  if (variable === undefined || variable.defs.length === 0) {
    return callee.name;
  }
  const definition = importDefinition(variable);
  return definition?.node.type === AST_NODE_TYPES.ImportSpecifier
    ? nameOf(definition.node.imported)
    : undefined;
}

export function isEffectCallback(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): node is EffectCallback {
  if (!isFunctionNode(node)) {
    return false;
  }
  const call = node.parent;
  if (call.type !== AST_NODE_TYPES.CallExpression || call.arguments[0] !== node) {
    return false;
  }
  const name = hookName(sourceCode, call.callee);
  return name !== undefined && effectHooks.has(name);
}

export function constFunctionOf(definition: TSESLint.Scope.Definition): FunctionNode | undefined {
  if (definition.type === TSESLint.Scope.DefinitionType.FunctionName) {
    return isFunctionNode(definition.node) ? definition.node : undefined;
  }
  const isConst =
    definition.type === TSESLint.Scope.DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier;
  return isConst ? functionValue(definition.node.init) : undefined;
}

function functionValue(init: TSESTree.VariableDeclarator['init']): FunctionNode | undefined {
  return init !== null && isFunctionNode(init) ? init : undefined;
}

const measures = new Set<string | undefined>([
  'clientHeight',
  'clientWidth',
  'innerHeight',
  'innerWidth',
  'offsetHeight',
  'offsetLeft',
  'offsetTop',
  'offsetWidth',
  'scrollHeight',
  'scrollLeft',
  'scrollTop',
  'scrollWidth',
]);
const domReads = new Set<string | undefined>([
  'getBoundingClientRect',
  'getClientRects',
  'getComputedStyle',
  'matchMedia',
]);

export function descendantsOf(root: TSESTree.Node): TSESTree.Node[] {
  const found = [root];
  for (const node of found) {
    appendAll(found, nodeChildren(node));
  }
  return found.slice(1);
}

export function readsDom(root: TSESTree.Node): boolean {
  return [root, ...descendantsOf(root)].some((node) =>
    node.type === AST_NODE_TYPES.MemberExpression
      ? !node.computed && measures.has(nameOf(node.property))
      : node.type === AST_NODE_TYPES.CallExpression && domReads.has(calleeNameOf(node.callee)),
  );
}

const customHookName = /^use[A-Z]/u;
const settling = new Set<string | undefined>(['then', 'catch', 'finally']);
const reactHooks = new Set([
  'useActionState',
  'useCallback',
  'useContext',
  'useDeferredValue',
  'useId',
  'useMemo',
  'useOptimistic',
  'useReducer',
  'useRef',
  'useState',
  'useSyncExternalStore',
  'useTransition',
]);

export function isCustomHookCall(node: TSESTree.Node): boolean {
  const name = node.type === AST_NODE_TYPES.CallExpression ? calleeNameOf(node.callee) : undefined;
  return name !== undefined && customHookName.test(name) && !reactHooks.has(name);
}

export function inAsyncCallback(node: TSESTree.Node): boolean {
  return ancestorsOf(node)
    .filter(isFunctionNode)
    .some(
      (fn) =>
        fn.async ||
        (fn.parent.type === AST_NODE_TYPES.CallExpression &&
          settling.has(calleeNameOf(fn.parent.callee))),
    );
}

export function isPropertyName(node: TSESTree.Identifier): boolean {
  const { parent } = node;
  const member = parent.type === AST_NODE_TYPES.MemberExpression && parent.property === node;
  const key = parent.type === AST_NODE_TYPES.Property && !parent.shorthand && parent.key === node;
  return (member || key) && !parent.computed;
}

export function guardsOf(call: TSESTree.Node, effect: TSESTree.Node): TSESTree.Node[] {
  const found: TSESTree.Node[] = [];
  let child = call;
  for (const ancestor of ancestorsOf(call)) {
    if (ancestor === effect) {
      break;
    }
    const isBranch =
      (ancestor.type === AST_NODE_TYPES.IfStatement ||
        ancestor.type === AST_NODE_TYPES.ConditionalExpression) &&
      ancestor.test !== child;
    if (isBranch) {
      found.push(ancestor.test);
    } else if (ancestor.type === AST_NODE_TYPES.LogicalExpression && ancestor.right === child) {
      found.push(ancestor.left);
    }
    child = ancestor;
  }
  return found;
}
