import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import {
  referencesOf,
  resolveConstant,
  resolveFunction,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { nameOf, nodeChildren } from '../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { isProcessMember } from '../process-members.mts';

const HANDLES_GIT_VARIABLES =
  /GIT_(?:DIR|INDEX_FILE|WORK_TREE|COMMON_DIR)\b|local-env-vars|["'`^/]GIT_["'`/)]/u;
const CLEANING_VERBS = 'assert|clean|clear|remove|sanitize|scrub|strip|unset|without';
const CLEANING_NAME = new RegExp(
  `\\b(?:${CLEANING_VERBS})\\w*git_?env(?:ironment)?(?:_?(?:isolated|unset|variables|vars))?$`,
  'iu',
);

function handles(context: SourceContext, node: TSESTree.Node): boolean {
  return HANDLES_GIT_VARIABLES.test(context.sourceCode.getText(node));
}

function isInheritedEnvironment(context: SourceContext, node: TSESTree.Node): boolean {
  return isProcessMember(resolveConstant(context, node), 'env');
}

function namesGitVariables(context: SourceContext, node: TSESTree.Node): boolean {
  const name = resolveConstant(context, node);
  return name.type !== AST_NODE_TYPES.Literal || handles(context, name);
}

function dropsVariable(
  context: SourceContext,
  target: TSESTree.Node,
  isEnvironment: (node: TSESTree.Node) => boolean,
): boolean {
  if (target.type !== AST_NODE_TYPES.MemberExpression || !isEnvironment(target.object)) {
    return false;
  }
  return target.computed ? namesGitVariables(context, target.property) : handles(context, target);
}

function isStatement(call: TSESTree.CallExpression): boolean {
  const { parent } = call.parent.type === AST_NODE_TYPES.AwaitExpression ? call.parent : call;
  return (
    parent.type === AST_NODE_TYPES.ExpressionStatement ||
    parent.type === AST_NODE_TYPES.ArrowFunctionExpression
  );
}

function calledName({ callee }: TSESTree.CallExpression): string {
  return nameOf(callee.type === AST_NODE_TYPES.MemberExpression ? callee.property : callee) ?? '';
}

function helperHandles(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const helper = resolveFunction(context, call.callee);
  return helper !== undefined && handles(context, helper);
}

function callCleans(
  context: SourceContext,
  call: TSESTree.CallExpression,
  isEnvironment: (node: TSESTree.Node) => boolean,
): boolean {
  const [first] = call.arguments;
  const name = calledName(call);
  if (first === undefined || !isEnvironment(first)) {
    return false;
  }
  return name === 'assign' || name === 'defineProperty'
    ? handles(context, call)
    : name === 'deleteProperty' || (isStatement(call) && helperHandles(context, call));
}

function spreadValues(context: SourceContext, node: TSESTree.Node): TSESTree.Node[] {
  return node.type === AST_NODE_TYPES.ObjectExpression
    ? node.properties
        .filter((entry) => entry.type === AST_NODE_TYPES.SpreadElement)
        .map(({ argument }) => resolveConstant(context, argument))
    : [];
}

function setsGitVariables(context: SourceContext, environment: TSESTree.Node): boolean {
  const objects = [resolveConstant(context, environment)];
  for (const value of objects) {
    if (
      handles(context, value) ||
      (value.type === AST_NODE_TYPES.CallExpression &&
        (CLEANING_NAME.test(calledName(value)) || helperHandles(context, value)))
    ) {
      return true;
    }
    appendAll(
      objects,
      spreadValues(context, value).filter((spread) => !objects.includes(spread)),
    );
  }
  return false;
}

function isBlank(context: SourceContext, node: TSESTree.Node): boolean {
  const value = resolveConstant(context, node);
  return value.type === AST_NODE_TYPES.Literal
    ? value.value === ''
    : value.type === AST_NODE_TYPES.Identifier && value.name === 'undefined';
}

function assignmentCleans(
  context: SourceContext,
  { left, right }: TSESTree.AssignmentExpression,
  isEnvironment: (node: TSESTree.Node) => boolean,
): boolean {
  return isEnvironment(left)
    ? setsGitVariables(context, right)
    : dropsVariable(context, left, isEnvironment) &&
        (handles(context, left) || isBlank(context, right));
}

function cleans(
  context: SourceContext,
  node: TSESTree.Node,
  isEnvironment: (node: TSESTree.Node) => boolean,
): boolean {
  if (node.type === AST_NODE_TYPES.UnaryExpression) {
    return node.operator === 'delete' && dropsVariable(context, node.argument, isEnvironment);
  }
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return assignmentCleans(context, node, isEnvironment);
  }
  return node.type === AST_NODE_TYPES.CallExpression && callCleans(context, node, isEnvironment);
}

function stubsVariable(context: SourceContext, call: TSESTree.CallExpression): boolean {
  const [name] = call.arguments;
  return calledName(call) === 'stubEnv' && name !== undefined && namesGitVariables(context, name);
}

export function cleansProcess(context: SourceContext): boolean {
  const { ast, text } = context.sourceCode;
  const handled = HANDLES_GIT_VARIABLES.test(text);
  function isEnvironment(node: TSESTree.Node): boolean {
    return isInheritedEnvironment(context, node);
  }
  return [...depthFirst<TSESTree.Node>(ast, nodeChildren)].some((node) => {
    if (
      node.type === AST_NODE_TYPES.CallExpression &&
      ((isStatement(node) && CLEANING_NAME.test(calledName(node))) ||
        (handled && stubsVariable(context, node)))
    ) {
      return true;
    }
    const replaces = node.type === AST_NODE_TYPES.AssignmentExpression && isEnvironment(node.left);
    return (handled || replaces) && cleans(context, node, isEnvironment);
  });
}

function isCleanedLater(context: SourceContext, environment: TSESTree.Node): boolean {
  if (environment.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const references = referencesOf(context, environment, environment.name);
  const uses = new Set<TSESTree.Node>(references.map(({ identifier }) => identifier));
  return references.some(({ identifier }) => {
    const { parent } = identifier;
    const holder = parent.type === AST_NODE_TYPES.MemberExpression ? parent.parent : parent;
    return cleans(context, holder, (node) => uses.has(node));
  });
}

export function cleansEnvironment(
  context: SourceContext,
  call: TSESTree.CallExpression,
  environment: TSESTree.Node | undefined,
): boolean {
  if (handles(context, call)) {
    return true;
  }
  return (
    environment !== undefined &&
    (setsGitVariables(context, environment) ||
      (HANDLES_GIT_VARIABLES.test(context.sourceCode.text) && isCleanedLater(context, environment)))
  );
}
