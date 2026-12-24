import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName } from '../../collections/costly-forms/repeated-runs.mts';
import { variableNamed, type SourceCode } from '../../typed/node-views.mts';
import { soleReturnedValue, unwrapped, isFunction } from '../../typed/syntax-views.mts';
import { isFsRead } from '../early-exits/pure-work.mts';

const READS = new Set(['readFile', 'readFileSync', 'readJson', 'readJsonSync']);

function isGlobalJson(sourceCode: SourceCode, owner: TSESTree.Node | undefined): boolean {
  if (owner?.type !== AST_NODE_TYPES.Identifier || owner.name !== 'JSON') {
    return false;
  }
  const variable = variableNamed(sourceCode, owner);
  return variable === undefined || variable.defs.length === 0;
}

export function isJsonParse(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  const owner =
    callee.type === AST_NODE_TYPES.MemberExpression ? unwrapped(callee.object) : undefined;
  return isGlobalJson(sourceCode, owner) && memberName(callee) === 'parse';
}

function isReadCall(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  const name = callee.type === AST_NODE_TYPES.Identifier ? callee.name : String(memberName(callee));
  return READS.has(name) && isFsRead(sourceCode, callee);
}

function parsedOrAwaited(
  sourceCode: SourceCode,
  value: TSESTree.Node,
): TSESTree.Node | boolean | undefined {
  if (value.type === AST_NODE_TYPES.AwaitExpression) {
    return value.argument;
  }
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(value.callee);
  return isJsonParse(sourceCode, callee) ? value.arguments[0] : isReadCall(sourceCode, callee);
}

export function isInputRead(sourceCode: SourceCode, node: TSESTree.Node | undefined): boolean {
  let item = node;
  while (item !== undefined) {
    const step = parsedOrAwaited(sourceCode, unwrapped(item));
    if (typeof step === 'boolean') {
      return step;
    }
    item = step;
  }
  return false;
}

export function readsPerElement(sourceCode: SourceCode, fn: TSESTree.Node | undefined): boolean {
  return fn !== undefined && isFunction(fn) && isInputRead(sourceCode, soleReturnedValue(fn));
}

export function isLiteralList(node: TSESTree.Node): boolean {
  return unwrapped(node).type === AST_NODE_TYPES.ArrayExpression;
}
