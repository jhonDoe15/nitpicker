import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { causeFix } from '../cause-fix.mts';
import { catchLoggingFix } from '../catch-logging-fix.mts';

function handlerOf(node: TSESTree.Node): TSESTree.CatchClause | undefined {
  if (node.type === AST_NODE_TYPES.CatchClause) {
    return node;
  }
  return node.parent ? handlerOf(node.parent) : undefined;
}

function causePlan(body: string, optionsIndex: number | undefined = 1) {
  const code = `try { run(); } catch (error) { ${body} }`;
  return probed({ code, selector: 'NewExpression' }, (context, node) => {
    const handler = handlerOf(node);
    return node.type === AST_NODE_TYPES.NewExpression && handler !== undefined
      ? causeFix(context.sourceCode, { wrapper: { optionsIndex }, node, handler })
      : undefined;
  })[0];
}

describe('adding the cause to a wrapping error', () => {
  it.each([
    'const error = 1; throw new Failure("x");',
    'throw new Failure(...parts);',
    'throw new Failure();',
    'throw new Failure("x", options);',
    'throw new Failure("x", { cause: other });',
  ])('leaves %s alone', (body) => {
    expect(causePlan(body)).toBeUndefined();
  });

  it('offers a fix for a plain wrapper', () => {
    expect(causePlan('throw new Failure("x");')).toBeTypeOf('function');
  });
});

describe('moving a caught error into a log field', () => {
  it.each([
    'log.error(a);',
    'log.error(a, b, c);',
    'log.error(/* keep */ a, b);',
    'log.error("x", "y");',
  ])('leaves %s alone', (code) => {
    const plans = probed({ code, selector: 'CallExpression' }, (context, node) =>
      node.type === AST_NODE_TYPES.CallExpression
        ? catchLoggingFix(context.sourceCode, node, () => false)
        : undefined,
    );
    expect(plans).toStrictEqual([undefined]);
  });
});
