import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { soleDefinition } from '../../analysis/constant-resolution.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import {
  calleeNameOf,
  constFunctionOf,
  isFunctionNode,
  nodesOutsideNestedFunctions,
  type FunctionNode,
} from '../react-effects.mts';
import { isPending, leaves, testOf } from './staleness.mts';
import type { Variable } from '../../caches/scope-names.mts';
import {
  bindingsIn,
  declaredBy,
  grown,
  mentions,
  mentionsOutsideAwaits,
  type Run,
  type Values,
} from './value-flow.mts';

const TEXT_EVENTS = new Set(['onChange', 'onInput', 'onChangeText']);
const LOCKS = new Set(['disabled', 'readOnly', 'editable', 'isDisabled', 'isReadOnly']);
const PACED = /debounce|throttle/iu;

function isFixed({ value }: TSESTree.JSXAttribute): boolean {
  return (
    value?.type === AST_NODE_TYPES.JSXExpressionContainer &&
    value.expression.type === AST_NODE_TYPES.Literal
  );
}

function isPaced(element: TSESTree.JSXOpeningElement): boolean {
  return (
    PACED.test(nameOf(element.name) ?? '') ||
    element.attributes.some((each) => {
      if (each.type !== AST_NODE_TYPES.JSXAttribute) {
        return false;
      }
      const name = nameOf(each.name) ?? '';
      return (LOCKS.has(name) && !isFixed(each)) || PACED.test(name);
    })
  );
}

function isHidden(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.JSXElement) {
    return isPaced(node.openingElement);
  }
  const isRender = isFunctionNode(node);
  return (isRender ? nodesOutsideNestedFunctions(node).filter(leaves) : [node]).some((branch) => {
    const test = testOf(branch);
    return test !== undefined && isPending(test);
  });
}

export function isLocked(attribute: TSESTree.JSXAttribute): boolean {
  return ancestorsOf(attribute).some(isHidden);
}

export function textHandler(attribute: TSESTree.JSXAttribute): TSESTree.Node | undefined {
  const { name, value } = attribute;
  const isText = TEXT_EVENTS.has(nameOf(name) ?? '');
  if (!isText || value?.type !== AST_NODE_TYPES.JSXExpressionContainer) {
    return undefined;
  }
  return value.expression;
}

function wrappedFunction({ init }: TSESTree.VariableDeclarator): FunctionNode | undefined {
  const isCallback =
    init?.type === AST_NODE_TYPES.CallExpression && calleeNameOf(init.callee) === 'useCallback';
  const callback = isCallback ? init.arguments[0] : undefined;
  return callback !== undefined && isFunctionNode(callback) ? callback : undefined;
}

export function functionBehind(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): FunctionNode | undefined {
  if (isFunctionNode(node)) {
    return node;
  }
  const definition =
    node.type === AST_NODE_TYPES.Identifier ? soleDefinition({ sourceCode }, node) : undefined;
  if (definition === undefined) {
    return undefined;
  }
  const isVariable = definition.type === TSESLint.Scope.DefinitionType.Variable;
  return constFunctionOf(definition) ?? (isVariable ? wrappedFunction(definition.node) : undefined);
}

export function functionName(fn: FunctionNode): string | undefined {
  if (fn.type === AST_NODE_TYPES.FunctionDeclaration) {
    return nameOf(fn.id);
  }
  const holder = fn.parent.type === AST_NODE_TYPES.CallExpression ? fn.parent.parent : fn.parent;
  return holder.type === AST_NODE_TYPES.VariableDeclarator ? nameOf(holder.id) : undefined;
}

function parametersOf(
  sourceCode: SourceCode,
  fn: FunctionNode,
  isText: (index: number) => boolean,
): Variable[] {
  const texts = fn.params.filter((_, index) => isText(index));
  return declaredBy(sourceCode, fn).filter((variable) =>
    variable.defs.some((definition) =>
      texts.some(
        (parameter) =>
          parameter.range[0] <= definition.name.range[0] &&
          definition.name.range[1] <= parameter.range[1],
      ),
    ),
  );
}

function textIn(sourceCode: SourceCode, fn: FunctionNode, start: readonly Variable[]): Values {
  return grown(start, bindingsIn(sourceCode, fn), (value, values) =>
    mentionsOutsideAwaits(sourceCode, value, values),
  );
}

function runsFrom(sourceCode: SourceCode, run: Run): Run[] {
  return nodesOutsideNestedFunctions(run.fn).flatMap((node) => {
    if (node.type !== AST_NODE_TYPES.CallExpression) {
      return [];
    }
    const fn = functionBehind(sourceCode, node.callee);
    if (fn === undefined || fn === run.fn) {
      return [];
    }
    const start = parametersOf(sourceCode, fn, (index) => {
      const argument = node.arguments[index];
      return argument !== undefined && mentions(sourceCode, argument, run.text);
    });
    return start.length === 0 ? [] : [{ fn, text: textIn(sourceCode, fn, start), call: node }];
  });
}

function extended(sourceCode: SourceCode, paths: readonly Run[][]): Run[][] {
  return paths.flatMap((path) =>
    path.slice(-1).flatMap((last) => runsFrom(sourceCode, last).map((next) => [...path, next])),
  );
}

export function runsOf(sourceCode: SourceCode, handler: FunctionNode): Run[][] {
  const start = parametersOf(sourceCode, handler, (index) => index === 0);
  const own = [[{ fn: handler, text: textIn(sourceCode, handler, start) }]];
  const called = extended(sourceCode, own);
  return [...own, ...called, ...extended(sourceCode, called)];
}
