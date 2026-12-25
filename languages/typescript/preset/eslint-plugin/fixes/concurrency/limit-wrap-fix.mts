import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../../rules/analysis/constant-resolution.mts';
import type { Context } from '../../rules/security/security-values.mts';
import { ancestorsOf } from '../../rules/analysis/ancestry/ancestry.mts';
import { freeName } from '../edits/names.mts';
import {
  hasCommentIn,
  inserting,
  replacing,
  type FixPlan,
  type ReportFix,
} from '../support/ranges.mts';
import { isUnderDeadline } from './facts/deadline-guard.mts';
import { mapShape } from './facts/map-shape.mts';
import { importingDependency, planWithImport } from './facts/package-facts.mts';
import { FAN_OUT_LIMIT } from './p-map-fix.mts';
import { largest, smallest } from '../../../../../../shared/lists/lists.mts';

const DEPENDENCY = { module: 'p-limit', local: 'pLimit', esmOnlyFrom: 4 };

function statementOf(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  for (const ancestor of ancestorsOf(call)) {
    if (isFunctionNode(ancestor)) {
      return undefined;
    }
    if (ancestor.parent?.type === AST_NODE_TYPES.BlockStatement) {
      return ancestor;
    }
  }
  return undefined;
}

function isInsideFunction(statement: TSESTree.Node): boolean {
  return ancestorsOf(statement).some(isFunctionNode);
}

function declaring(context: Context, statement: TSESTree.Node, text: string): FixPlan {
  const { sourceCode } = context;
  const lineStart = sourceCode.text.lastIndexOf('\n', statement.range[0] - 1) + 1;
  const indent = sourceCode.text.slice(lineStart, statement.range[0]);
  return /^[ \t]*$/u.test(indent)
    ? inserting(statement.range[0], `${text}\n${indent}`)
    : inserting(statement.range[0], `${text} `);
}

function wrappingBody(
  context: Context,
  callback: TSESTree.ArrowFunctionExpression,
  limiter: string,
): FixPlan | undefined {
  const { sourceCode } = context;
  const tokens = sourceCode.getTokens(callback);
  const arrows = tokens.filter(
    (token) => token.value === '=>' && token.range[1] <= callback.body.range[0],
  );
  const arrowEnd = largest(arrows.map((token) => token.range[1]));
  const after = tokens.filter((token) => token.range[0] >= arrowEnd);
  const start = smallest(after.map((token) => token.range[0]));
  if (hasCommentIn(sourceCode, [arrowEnd - '=>'.length, start])) {
    return undefined;
  }
  const body = sourceCode.text.slice(start, callback.range[1]);
  const inner = callback.async ? 'async ' : '';
  return replacing([arrowEnd, callback.range[1]], ` ${limiter}(${inner}() => ${body})`);
}

function wrappableStatement(
  context: Context,
  call: TSESTree.CallExpression,
): TSESTree.Node | undefined {
  const statement = statementOf(call);
  return statement !== undefined && isInsideFunction(statement) && !isUnderDeadline(context, call)
    ? statement
    : undefined;
}

export function limitWrapFix(
  context: Context,
  call: TSESTree.CallExpression,
): ReportFix | undefined {
  const shape = mapShape(call);
  const statement = wrappableStatement(context, call);
  if (
    shape === undefined ||
    shape.callback.type !== AST_NODE_TYPES.ArrowFunctionExpression ||
    statement === undefined
  ) {
    return undefined;
  }
  const edit = importingDependency(context, call, DEPENDENCY);
  const limiter = freeName(context.sourceCode, { sites: [call], within: call, base: 'limit' });
  if (edit === undefined || limiter === undefined) {
    return undefined;
  }
  const creation = `const ${limiter} = ${edit.local}(${String(FAN_OUT_LIMIT)});`;
  const body = wrappingBody(context, shape.callback, limiter);
  return body === undefined
    ? undefined
    : planWithImport(edit, [declaring(context, statement, creation), body]);
}
