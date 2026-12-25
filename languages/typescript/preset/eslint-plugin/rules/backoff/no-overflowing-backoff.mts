import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { enclosingUnit } from '../support/flow/enclosing-unit.mts';
import { escapeText as escapeRegExp, mathMethodOf, unwrap } from '../support/flow/guard-forms.mts';

type MessageId = 'overflowingShift' | 'unboundedPower';
type Context = Readonly<TSESLint.RuleContext<MessageId, []>>;
type Growth = { readonly exponent: TSESTree.Node; readonly shift: boolean };

const RETRY_NAME = /attempt|retr(?:y|ies)|tries|backoff|failure/iu;
const TIMER_CALL = /^(?:setTimeout|sleep|delay|wait|waitFor|timeout)$/iu;

function isNumber(node: TSESTree.Node, value: number): boolean {
  return node.type === AST_NODE_TYPES.Literal && node.value === value;
}

function isExponent(node: TSESTree.Node | undefined): node is TSESTree.Expression {
  return (
    node !== undefined &&
    node.type !== AST_NODE_TYPES.Literal &&
    node.type !== AST_NODE_TYPES.SpreadElement
  );
}

function operatorGrowth(value: TSESTree.BinaryExpression): Growth | undefined {
  if (value.right.type === AST_NODE_TYPES.Literal) {
    return undefined;
  }
  if (value.operator === '**' && isNumber(value.left, 2)) {
    return { exponent: value.right, shift: false };
  }
  return value.operator === '<<' && isNumber(value.left, 1)
    ? { exponent: value.right, shift: true }
    : undefined;
}

function powGrowth(value: TSESTree.CallExpression): Growth | undefined {
  const [base, exponent] = value.arguments;
  return mathMethodOf(value) === 'pow' &&
    value.arguments.length === 2 &&
    base !== undefined &&
    isNumber(base, 2) &&
    isExponent(exponent)
    ? { exponent, shift: false }
    : undefined;
}

function growthOf(node: TSESTree.Node): Growth | undefined {
  const value = unwrap(node);
  if (value.type === AST_NODE_TYPES.BinaryExpression) {
    return operatorGrowth(value);
  }
  return value.type === AST_NODE_TYPES.CallExpression ? powGrowth(value) : undefined;
}

function offsetBase(value: TSESTree.Node): TSESTree.Node | undefined {
  return value.type === AST_NODE_TYPES.BinaryExpression &&
    (value.operator === '-' || value.operator === '+') &&
    value.right.type === AST_NODE_TYPES.Literal
    ? value.left
    : undefined;
}

function coreOf(node: TSESTree.Node): TSESTree.Node {
  let core = unwrap(node);
  const pending = [core];
  for (const value of pending) {
    core = value;
    const base = offsetBase(value);
    if (base !== undefined) {
      pending.push(unwrap(base));
    }
  }
  return core;
}

function nameOf(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return node.name;
  }
  return node.type === AST_NODE_TYPES.MemberExpression &&
    node.property.type === AST_NODE_TYPES.Identifier
    ? node.property.name
    : undefined;
}

function isBounded(context: Context, node: TSESTree.Node, exponent: TSESTree.Node): boolean {
  const text = context.sourceCode.getText(enclosingUnit(node));
  const name = escapeRegExp(context.sourceCode.getText(coreOf(exponent)));
  const forms = [
    `Math\\.min\\(\\s*${name}\\s*,`,
    `Math\\.min\\([^,)]*,\\s*${name}\\s*\\)`,
    `\\b${name}\\s*[<>]=?(?![<>])`,
    `(?<![<>])[<>]=?\\s*${name}\\b`,
  ];
  return new RegExp(forms.join('|'), 'u').test(text);
}

function isTimerArgument(node: TSESTree.Node): boolean {
  let current = node;
  for (const parent of ancestorsOf(node)) {
    if (
      parent.type === AST_NODE_TYPES.CallExpression &&
      parent.arguments.some((argument) => argument === current)
    ) {
      const callee = nameOf(parent.callee);
      return callee !== undefined && TIMER_CALL.test(callee);
    }
    if (
      parent.type !== AST_NODE_TYPES.BinaryExpression &&
      parent.type !== AST_NODE_TYPES.TSAsExpression &&
      parent.type !== AST_NODE_TYPES.TemplateLiteral
    ) {
      return false;
    }
    current = parent;
  }
  return false;
}

function clamped(context: Context, product: TSESTree.Node): boolean {
  for (const parent of ancestorsOf(product)) {
    if (mathMethodOf(parent) === 'min') {
      return true;
    }
    if (
      parent.type === AST_NODE_TYPES.VariableDeclarator &&
      parent.id.type === AST_NODE_TYPES.Identifier
    ) {
      const text = context.sourceCode.getText(enclosingUnit(parent));
      return new RegExp(`Math\\.min\\([^)]*\\b${escapeRegExp(parent.id.name)}\\b`, 'u').test(text);
    }
    if (
      parent.type !== AST_NODE_TYPES.BinaryExpression &&
      parent.type !== AST_NODE_TYPES.TSAsExpression
    ) {
      return false;
    }
  }
  return false;
}

function delaysRetries(context: Context, node: TSESTree.Node, growth: Growth): boolean {
  const retry = RETRY_NAME.test(nameOf(coreOf(growth.exponent)) ?? '');
  return (retry || isTimerArgument(node)) && (growth.shift || !clamped(context, node));
}

function unboundedGrowth(context: Context, node: TSESTree.BinaryExpression): Growth | undefined {
  if (node.operator !== '*') {
    return undefined;
  }
  const growth = growthOf(node.left) ?? growthOf(node.right);
  if (growth === undefined || isBounded(context, node, growth.exponent)) {
    return undefined;
  }
  return delaysRetries(context, node, growth) ? growth : undefined;
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Do not compute an exponential backoff delay that overflows for large attempt counts',
    },
    schema: [],
    messages: {
      overflowingShift:
        '`1 << {{exponent}}` wraps around at 32 bits, so the delay turns negative or ' +
        'small for a large `{{exponent}}`; cap the exponent (`Math.min({{exponent}}, ' +
        '10)`) before the shift, or use `2 ** {{exponent}}` and clamp the delay with ' +
        '`Math.min`.',
      unboundedPower:
        '`2 ** {{exponent}}` grows without limit, so the delay reaches `Infinity` ' +
        'and `setTimeout` treats a delay above 2147483647 ms as 1 ms (retries then ' +
        'spin); clamp it with `Math.min(delay, maxDelay)`, or cap `{{exponent}}` ' +
        'first.',
    },
  },
  create(context) {
    return {
      BinaryExpression(node) {
        const growth = unboundedGrowth(context, node);
        if (growth === undefined) {
          return;
        }
        context.report({
          node,
          messageId: growth.shift ? 'overflowingShift' : 'unboundedPower',
          data: { exponent: context.sourceCode.getText(growth.exponent) },
        });
      },
    };
  },
};
