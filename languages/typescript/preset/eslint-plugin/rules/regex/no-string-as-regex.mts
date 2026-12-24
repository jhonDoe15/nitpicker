import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import {
  referencesOf,
  resolveConstant,
  soleDefinition,
  stringValue,
} from '../analysis/constant-resolution.mts';
import { typeServices, unwrapped } from '../security/security-values.mts';
import { callbackReceiverOf } from '../typed/callback-receivers.mts';
import { nameOf } from '../typed/node-views.mts';
import { calleeNameOf, isFunction, operandsOf } from '../typed/syntax-views.mts';
import { ts } from '../typed/typescript-views.mts';
import { dependsOnInput } from './input-dependence.mts';

type Node = TSESTree.Node;
type Context = TSESLint.RuleContext<'stringPattern' | 'unescapedValue', readonly unknown[]>;
type State = {
  readonly context: Context;
  readonly checker: TypeScript.TypeChecker;
  readonly typeOf: (node: Node) => TypeScript.Type;
};
type Docs = { readonly requiresTypeChecking: boolean };

const PATTERN_METHODS = new Set<string>(['match', 'matchAll', 'search']);
const ELEMENT_CALLBACKS = new Set<string | undefined>([
  'every',
  'filter',
  'find',
  'findIndex',
  'flatMap',
  'forEach',
  'map',
  'some',
]);
const { DefinitionType } = TSESLint.Scope;
const RUNTIME_STRING_FLAGS = ts.TypeFlags.String | ts.TypeFlags.TemplateLiteral;

function isStringType(type: TypeScript.Type): boolean {
  const parts = type.isUnion() ? type.types : [type];
  return parts.length > 0 && parts.every((part) => (part.flags & ts.TypeFlags.StringLike) !== 0);
}

function isRuntimeStringType(type: TypeScript.Type): boolean {
  const parts = type.isUnion() ? type.types : [type];
  return parts.some((part) => (part.flags & RUNTIME_STRING_FLAGS) !== 0);
}

function isRawTemplate(node: Node): node is TSESTree.TaggedTemplateExpression {
  return (
    node.type === AST_NODE_TYPES.TaggedTemplateExpression &&
    node.tag.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(node.tag.object) === 'String' &&
    nameOf(node.tag.property) === 'raw'
  );
}

function patternParts(node: Node): readonly Node[] {
  const target = unwrapped(node);
  if (target.type === AST_NODE_TYPES.TemplateLiteral) {
    return target.expressions;
  }
  if (isRawTemplate(target)) {
    return target.quasi.expressions;
  }
  if (target.type === AST_NODE_TYPES.BinaryExpression && target.operator === '+') {
    const parts = operandsOf(target, '+');
    const hasText = parts.some((part) => stringValue(part) !== undefined);
    return hasText ? parts.filter((part) => stringValue(part) === undefined) : [];
  }
  return [];
}

function callbackList(fn: Node, name: Node): Node | undefined {
  const call = fn.parent;
  const takesElement =
    call?.type === AST_NODE_TYPES.CallExpression &&
    ELEMENT_CALLBACKS.has(calleeNameOf(call.callee)) &&
    call.arguments[0] === fn &&
    isFunction(fn) &&
    fn.params[0] === name;
  return takesElement ? callbackReceiverOf(fn) : undefined;
}

function isReassigned(
  context: Context,
  identifier: TSESTree.Identifier,
  definition: TSESLint.Scope.Definition | undefined,
): boolean {
  return referencesOf(context, identifier, identifier.name).some(
    (reference) => reference.isWrite() && reference.identifier !== definition?.name,
  );
}

function takenFrom(context: Context, identifier: TSESTree.Identifier): Node | undefined {
  const definition = soleDefinition(context, identifier);
  if (isReassigned(context, identifier, definition)) {
    return undefined;
  }
  if (definition?.type === DefinitionType.Parameter) {
    return callbackList(definition.name.parent, definition.name);
  }
  if (definition?.type !== DefinitionType.Variable) {
    return undefined;
  }
  const loop = definition.parent.parent;
  return loop.type === AST_NODE_TYPES.ForOfStatement && loop.left === definition.parent
    ? loop.right
    : undefined;
}

function listedPatterns(context: Context, pattern: Node): readonly Node[] {
  const identifier = unwrapped(pattern);
  const list =
    identifier.type === AST_NODE_TYPES.Identifier
      ? resolveConstant(context, takenFrom(context, identifier))
      : undefined;
  if (list?.type !== AST_NODE_TYPES.ArrayExpression) {
    return [];
  }
  return list.elements.flatMap((element) =>
    element === null || element.type === AST_NODE_TYPES.SpreadElement
      ? []
      : [resolveConstant(context, element)],
  );
}

function isRegExpConstruction(node: TSESTree.CallExpression | TSESTree.NewExpression): boolean {
  return node.callee.type === AST_NODE_TYPES.Identifier && node.callee.name === 'RegExp';
}

function isPatternSource(state: State, node: Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    nameOf(node.property) === 'source' &&
    state.typeOf(node.object).getSymbol()?.getName() === 'RegExp'
  );
}

function isRuntimeValue(state: State, part: Node): boolean {
  const target = unwrapped(part);
  if (isPatternSource(state, target)) {
    return false;
  }
  if (stringValue(resolveConstant(state.context, target)) !== undefined) {
    return false;
  }
  const type = state.checker.getBaseConstraintOfType(state.typeOf(target)) ?? state.typeOf(target);
  return isRuntimeStringType(type) && dependsOnInput(state.context, target);
}

function checkConstruction(
  state: State,
  node: TSESTree.CallExpression | TSESTree.NewExpression,
): void {
  const [pattern] = node.arguments;
  if (pattern === undefined || !isRegExpConstruction(node)) {
    return;
  }
  const listed = listedPatterns(state.context, pattern);
  const written = listed.length === 0 ? [pattern] : listed;
  const runtime = written.flatMap(patternParts).find((part) => isRuntimeValue(state, part));
  if (runtime !== undefined) {
    state.context.report({
      node: listed.length === 0 ? runtime : pattern,
      messageId: 'unescapedValue',
      data: { value: state.context.sourceCode.getText(unwrapped(runtime)) },
    });
  }
}

function checkStringArgument(state: State, node: TSESTree.CallExpression): void {
  const method = calleeNameOf(node.callee);
  const [argument] = node.arguments;
  if (
    node.callee.type !== AST_NODE_TYPES.MemberExpression ||
    method === undefined ||
    !PATTERN_METHODS.has(method) ||
    argument === undefined ||
    argument.type === AST_NODE_TYPES.SpreadElement
  ) {
    return;
  }
  if (isStringType(state.typeOf(node.callee.object)) && isStringType(state.typeOf(argument))) {
    state.context.report({ node: argument, messageId: 'stringPattern', data: { method } });
  }
}

export const rule: TSESLint.RuleModule<'stringPattern' | 'unescapedValue', [], Docs> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow passing a string to match(), matchAll() or search(), and building a regex from an unescaped runtime string',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      stringPattern:
        'Use `includes`, `startsWith`, `indexOf` or `===` for plain text, or pass a RegExp (`/…/` or `new RegExp(pattern)`) when the string is meant as a pattern. `{{ method }}()` compiles a string argument as a regex, so `.`, `*`, `?`, `(` and the other metacharacters in it change what matches.',
      unescapedValue:
        "Escape `{{ value }}` with the project's escape helper (`escapeRegExp({{ value }})`, or `RegExp.escape` on a runtime that has it), interpolate a RegExp's `.source` when the value is meant as a pattern, or compare plain text with `includes` or `startsWith`. Built into this regex unescaped, the metacharacters in it change the pattern.",
    },
  },
  create(context) {
    const services = typeServices(context);
    if (services === undefined) {
      return {};
    }
    const state: State = {
      context,
      checker: services.program.getTypeChecker(),
      typeOf: (node: Node) => services.getTypeAtLocation(node),
    };
    return {
      NewExpression(node) {
        checkConstruction(state, node);
      },
      CallExpression(node) {
        checkConstruction(state, node);
        checkStringArgument(state, node);
      },
    };
  },
};
