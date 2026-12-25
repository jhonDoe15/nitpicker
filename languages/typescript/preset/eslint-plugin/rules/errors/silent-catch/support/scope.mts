import { AST_NODE_TYPES, ASTUtils, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { contains } from '../../../analysis/ancestry/ancestry.mts';
import type { SourceCode } from '../../../typed/node-views.mts';
import { lastName, memberName, unwrap } from './names.mts';

const COLLECTING: ReadonlySet<string> = new Set([
  'push',
  'unshift',
  'concat',
  'add',
  'append',
  'set',
]);

export function variableOf(
  sourceCode: SourceCode,
  identifier: TSESTree.Node,
): TSESLint.Scope.Variable | undefined {
  if (identifier.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  return ASTUtils.findVariable(sourceCode.getScope(identifier), identifier) ?? undefined;
}

export function localVariable(
  sourceCode: SourceCode,
  identifier: TSESTree.Node,
  within: TSESTree.Node,
): TSESLint.Scope.Variable | undefined {
  const variable = variableOf(sourceCode, identifier);
  return variable?.defs.some((def) => contains(within, def.name)) === true ? variable : undefined;
}

export function collectsLocally(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  within: TSESTree.Node,
): boolean {
  const { callee } = call;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    COLLECTING.has(memberName(callee) ?? '') &&
    madeWithin(sourceCode, unwrap(callee.object), within)
  );
}

const LITERALS: ReadonlySet<string> = new Set([
  AST_NODE_TYPES.Literal,
  AST_NODE_TYPES.TemplateLiteral,
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ObjectExpression,
]);
const FRESH_CALLS: ReadonlySet<string> = new Set(['Array.from', 'Array.of', 'Object.create']);

function initialValue(
  sourceCode: SourceCode,
  identifier: TSESTree.Node,
  within: TSESTree.Node,
): TSESTree.Node | undefined {
  const def = variableOf(sourceCode, identifier)?.defs.find((each) => contains(within, each.name));
  if (def?.node.type !== AST_NODE_TYPES.VariableDeclarator || def.node.id !== def.name) {
    return undefined;
  }
  return def.node.init === null ? undefined : unwrap(def.node.init);
}

function isEmptyNew(value: TSESTree.Node): boolean {
  return (
    value.type === AST_NODE_TYPES.NewExpression &&
    value.arguments.every((argument) => LITERALS.has(unwrap(argument).type))
  );
}

function isFresh(sourceCode: SourceCode, value: TSESTree.Node, within: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return value.arguments.every((argument) => {
      const given = unwrap(argument);
      const source = initialValue(sourceCode, given, within);
      return (
        LITERALS.has(given.type) ||
        (source !== undefined && (LITERALS.has(source.type) || isEmptyNew(source)))
      );
    });
  }
  if (value.type === AST_NODE_TYPES.CallExpression) {
    const callee = unwrap(value.callee);
    const owner =
      callee.type === AST_NODE_TYPES.MemberExpression ? lastName(callee.object) : undefined;
    return FRESH_CALLS.has(`${owner ?? ''}.${memberName(callee) ?? ''}`);
  }
  return LITERALS.has(value.type);
}

function madeWithin(
  sourceCode: SourceCode,
  identifier: TSESTree.Node,
  within: TSESTree.Node,
): boolean {
  const value = initialValue(sourceCode, identifier, within);
  return value !== undefined && isFresh(sourceCode, value, within);
}
