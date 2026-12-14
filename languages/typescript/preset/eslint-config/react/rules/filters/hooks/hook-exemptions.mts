import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import { withReportFilter } from '../../../../typed/rule-views.mts';
import { nodesOutsideNestedFunctions } from '../../../../../eslint-plugin/rules/react/react-effects.mts';
import { ancestorsOf, isNode } from '../../../../../eslint-plugin/rules/typed/node-views.mts';

type Node = TSESTree.Node;
type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionDeclaration | TSESTree.FunctionExpression;
type HookScope = { readonly hook: Node; readonly fn: FunctionNode; readonly filename: string };
type Exemption = (scope: HookScope) => boolean;
/** A branch on the way to a hook: its condition, or `untested` when the branch has none to read (a loop, a `catch`). */
type Guard = Node | 'untested';

const STORY_FILE = /\.stories\.[cm]?[jt]sx?$/u;
const HOOK_NAME = /^use(?:[A-Z0-9].*)?$/u;
const STORY_FUNCTION_KEYS = new Set(['render', 'decorators']);
const EQUALITY = new Set(['===', '!==', '==', '!=']);
const EXITS = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.ThrowStatement]);
const OUTSIDE_COMPONENT =
  'that is neither a React function component nor a custom React Hook function.';
const IN_CLASS = 'cannot be called in a class component.';
const CONDITIONAL = 'is called conditionally.';
const EARLY_RETURN = 'early return?';

function isFunction(node: Node): node is FunctionNode {
  return (
    node.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node.type === AST_NODE_TYPES.FunctionDeclaration ||
    node.type === AST_NODE_TYPES.FunctionExpression
  );
}

function keyName(node: Node | undefined): string | undefined {
  if (node?.type !== AST_NODE_TYPES.Property && node?.type !== AST_NODE_TYPES.MethodDefinition) {
    return undefined;
  }
  return !node.computed && node.key.type === AST_NODE_TYPES.Identifier ? node.key.name : undefined;
}

function isFixtureUse({ hook, fn }: HookScope): boolean {
  return (
    hook.type === AST_NODE_TYPES.Identifier &&
    hook.name === 'use' &&
    fn.params.some((param) => param.type === AST_NODE_TYPES.Identifier && param.name === 'use')
  );
}

function isStaticHookMethod({ fn }: HookScope): boolean {
  const method = fn.parent;
  return (
    method.type === AST_NODE_TYPES.MethodDefinition &&
    method.static &&
    method.kind === 'method' &&
    HOOK_NAME.test(keyName(method) ?? '')
  );
}

function isNodeEnv(node: Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier &&
    node.property.name === 'NODE_ENV' &&
    node.object.type === AST_NODE_TYPES.MemberExpression &&
    !node.object.computed &&
    node.object.property.type === AST_NODE_TYPES.Identifier &&
    node.object.property.name === 'env' &&
    node.object.object.type === AST_NODE_TYPES.Identifier &&
    node.object.object.name === 'process'
  );
}

function isStringLiteral(node: Node): boolean {
  return node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string';
}

function isBuildGuard(test: Node): boolean {
  return (
    test.type === AST_NODE_TYPES.BinaryExpression &&
    EQUALITY.has(test.operator) &&
    ((isNodeEnv(test.left) && isStringLiteral(test.right)) ||
      (isStringLiteral(test.left) && isNodeEnv(test.right)))
  );
}

const BRANCHING = new Set<string>([
  AST_NODE_TYPES.SwitchCase,
  AST_NODE_TYPES.ChainExpression,
  AST_NODE_TYPES.TryStatement,
  AST_NODE_TYPES.CatchClause,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.AssignmentPattern,
]);

function branchTest(child: Node, parent: Node): Guard | undefined {
  if (
    parent.type === AST_NODE_TYPES.IfStatement ||
    parent.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return parent.test === child ? undefined : parent.test;
  }
  if (parent.type === AST_NODE_TYPES.LogicalExpression) {
    return parent.right === child && parent.operator !== '??' ? parent.left : undefined;
  }
  return BRANCHING.has(parent.type) ? 'untested' : undefined;
}

function guardsUpTo(hook: Node, fn: FunctionNode): Guard[] {
  const tests: Guard[] = [];
  let child = hook;
  for (const parent of ancestorsOf(hook)) {
    if (parent === fn) {
      return tests;
    }
    const test = branchTest(child, parent);
    if (test !== undefined) {
      tests.push(test);
    }
    child = parent;
  }
  return tests;
}

/** Whether a `return` or `throw` of the function itself, not of a function nested in it, ends before the hook starts. */
function exitsBefore(hook: Node, fn: FunctionNode): boolean {
  const [hookStart] = hook.range;
  return nodesOutsideNestedFunctions(fn.body).some(
    (node) => EXITS.has(node.type) && node.range[1] <= hookStart,
  );
}

function isStoryFunction({ hook, fn, filename }: HookScope): boolean {
  const holder = fn.parent.type === AST_NODE_TYPES.ArrayExpression ? fn.parent.parent : fn.parent;
  return (
    STORY_FILE.test(filename) &&
    STORY_FUNCTION_KEYS.has(keyName(holder) ?? '') &&
    guardsUpTo(hook, fn).length === 0 &&
    !exitsBefore(hook, fn)
  );
}

function isBuildGuarded({ hook, fn }: HookScope): boolean {
  const tests = guardsUpTo(hook, fn);
  return (
    tests.length > 0 &&
    tests.every((test) => test !== 'untested' && isBuildGuard(test)) &&
    !exitsBefore(hook, fn)
  );
}

function exemptionsFor(message: string): Exemption[] {
  if (message.includes(OUTSIDE_COMPONENT)) {
    return [isStoryFunction, isFixtureUse];
  }
  if (message.includes(IN_CLASS)) {
    return [isStaticHookMethod];
  }
  return message.includes(CONDITIONAL) && !message.includes(EARLY_RETURN) ? [isBuildGuarded] : [];
}

function reportedNode(context: Rule.RuleContext, descriptor: Rule.ReportDescriptor): unknown {
  if ('node' in descriptor) {
    return descriptor.node;
  }
  const { loc } = descriptor;
  const start = 'start' in loc ? loc.start : loc;
  const { sourceCode } = context;
  // A replayed report can carry a position outside this file, which `getIndexFromLoc` throws on.
  const line = start.line < 1 ? undefined : sourceCode.lines.at(start.line - 1);
  const isInside = line !== undefined && start.column >= 0 && start.column <= line.length;
  return isInside ? sourceCode.getNodeByRangeIndex(sourceCode.getIndexFromLoc(start)) : undefined;
}

function hookCallee(node: Node): Node | undefined {
  return [node, ...ancestorsOf(node)].find(
    (item) => item.parent?.type === AST_NODE_TYPES.CallExpression && item.parent.callee === item,
  );
}

function isExempt(context: Rule.RuleContext, descriptor: Rule.ReportDescriptor): boolean {
  const message = 'message' in descriptor ? descriptor.message : '';
  const exemptions = exemptionsFor(message);
  const node = exemptions.length === 0 ? undefined : reportedNode(context, descriptor);
  const hook = isNode(node) ? hookCallee(node) : undefined;
  const fn = hook === undefined ? undefined : ancestorsOf(hook).find(isFunction);
  return (
    hook !== undefined &&
    fn !== undefined &&
    exemptions.some((exempt) => exempt({ hook, fn, filename: context.filename }))
  );
}

/** `react-hooks/rules-of-hooks` without its reports on Storybook render and decorator functions, Playwright fixture
 * `use` callbacks, static hook methods of a class, and hooks behind a `process.env.NODE_ENV` build-time guard. */
export function withHookExemptions(rule: Rule.RuleModule): Rule.RuleModule {
  return withReportFilter(
    rule,
    (context) => (descriptor) => (isExempt(context, descriptor) ? undefined : descriptor),
  );
}
