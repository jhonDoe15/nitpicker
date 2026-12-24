import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Callback } from '../../../rules/typed/syntax-views.mts';
import { hasSingleType } from '../../../rules/support/array-items.mts';
import type { Context } from '../../../rules/security/security-values.mts';
import { startsFromSizedArray } from '../support/fresh-arrays.mts';
import { replacing, type FixPlan } from '../../support/ranges.mts';
import {
  asExpressionBody,
  expressionText,
  reduceSite,
  rewrittenCall,
  type ReduceSite,
} from './reduce-site.mts';
import { hasProperty } from '../../../rules/support/checked-types.mts';
import { hasDenseDefiniteArrayType } from './type-proofs.mts';

const FLAT_MAP = 'flatMap';

type Rewrite = { readonly method: 'map' | typeof FLAT_MAP; readonly result: string };

function appendedTail(site: ReduceSite): readonly TSESTree.Node[] | undefined {
  const { result, accumulator } = site;
  if (result.type !== AST_NODE_TYPES.ArrayExpression) {
    return undefined;
  }
  const [lead, ...tail] = result.elements;
  const reference = accumulator.references[0]?.identifier;
  const present = tail.filter((element) => element !== null);
  return lead?.type === AST_NODE_TYPES.SpreadElement &&
    lead.argument === reference &&
    present.length === tail.length &&
    present.length > 0
    ? present
    : undefined;
}

function singleRewrite(context: Context, only: TSESTree.Node): Rewrite | undefined {
  const { sourceCode } = context;
  if (only.type === AST_NODE_TYPES.SpreadElement) {
    return hasDenseDefiniteArrayType(context, only.argument)
      ? { method: FLAT_MAP, result: expressionText(sourceCode, only.argument) }
      : undefined;
  }
  return { method: 'map', result: expressionText(sourceCode, only) };
}

function rewriteOf(context: Context, tail: readonly TSESTree.Node[]): Rewrite | undefined {
  if (tail.length > 1) {
    const items = context.sourceCode.text.slice(tail[0]?.range[0], tail.at(-1)?.range[1]);
    return { method: FLAT_MAP, result: `[${items}]` };
  }
  const [rewrite] = tail.map((only) => singleRewrite(context, only));
  return rewrite;
}

function hasSingleResult(context: Context, tail: readonly TSESTree.Node[]): boolean {
  const [only] = tail;
  return (
    tail.length !== 1 ||
    only?.type !== AST_NODE_TYPES.SpreadElement ||
    hasSingleType(context, only.argument)
  );
}

function isUnsupported(
  context: Context,
  site: ReduceSite,
  { tail, rewrite }: { readonly tail: readonly TSESTree.Node[]; readonly rewrite: Rewrite },
): boolean {
  return (
    startsFromSizedArray(site.receiver) ||
    !hasSingleResult(context, tail) ||
    (rewrite.method === FLAT_MAP && !hasProperty(context, site.receiver, FLAT_MAP))
  );
}

function fixOf(context: Context, callback: Callback): FixPlan | undefined {
  const site = reduceSite(context, callback, 'array');
  const tail = site === undefined ? undefined : appendedTail(site);
  const rewrite = tail === undefined ? undefined : rewriteOf(context, tail);
  if (
    site === undefined ||
    rewrite === undefined ||
    tail === undefined ||
    isUnsupported(context, site, { tail, rewrite })
  ) {
    return undefined;
  }
  const result = asExpressionBody(site, rewrite.result);
  return replacing(
    site.call.range,
    rewrittenCall(context.sourceCode, site, { method: rewrite.method, result }),
  );
}

export function reduceArrayFix(context: Context, callback: TSESTree.Node): FixPlan | undefined {
  return callback.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    callback.type === AST_NODE_TYPES.FunctionExpression
    ? fixOf(context, callback)
    : undefined;
}
