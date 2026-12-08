import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../analysis/ancestry.mts';
import { isTagRead, staticCallee } from '../effect-project.mts';

export type TagCheck = TSESTree.BinaryExpression | TSESTree.SwitchStatement;

const EQUALITY = new Set(['===', '!==', '==', '!=']);
const FUNCTIONS = new Set<string>([
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.FunctionExpression,
]);
const CATCH_METHODS = new Set(['catch', 'catchAll', 'catchIf', 'catchSome', 'catchAllDefect']);

function isLiteralText(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string') ||
    (node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0)
  );
}

export function tagCheckOf(node: TSESTree.Node): TagCheck | undefined {
  if (node.type === AST_NODE_TYPES.SwitchStatement) {
    return isTagRead(node.discriminant) ? node : undefined;
  }
  if (node.type !== AST_NODE_TYPES.BinaryExpression || !EQUALITY.has(node.operator)) {
    return undefined;
  }
  const { left, right } = node;
  const compares =
    (isTagRead(left) && isLiteralText(right)) || (isTagRead(right) && isLiteralText(left));
  return compares ? node : undefined;
}

function isEffectCatch(call: TSESTree.CallExpression): boolean {
  const callee = staticCallee(call);
  return callee?.owner === 'Effect' && CATCH_METHODS.has(callee.method);
}

export function catchHandlerOf(check: TSESTree.Node): TSESTree.CallExpression | undefined {
  const chain = [check, ...ancestorsOf(check)];
  return chain
    .filter((node): node is TSESTree.CallExpression => node.type === AST_NODE_TYPES.CallExpression)
    .find(
      (call) =>
        isEffectCatch(call) &&
        call.arguments.some((argument) => FUNCTIONS.has(argument.type) && chain.includes(argument)),
    );
}

export function onTagChecks(report: (check: TagCheck) => void): TSESLint.RuleListener {
  function visit(node: TSESTree.Node): void {
    const check = tagCheckOf(node);
    if (check !== undefined) {
      report(check);
    }
  }
  return { BinaryExpression: visit, SwitchStatement: visit };
}
