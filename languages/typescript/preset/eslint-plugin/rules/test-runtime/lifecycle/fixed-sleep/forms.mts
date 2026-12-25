import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  constantNumber,
  findVariable,
  isFunctionNode,
  resolveFunction,
  type SourceContext,
} from '../../../analysis/constant-resolution.mts';
import { memberName } from '../../../analysis/test-code-analysis.mts';
import type { ModuleBindings } from '../../../analysis/subprocess-calls.mts';
import { functionBinding, nameOf } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';
import { enclosingFunction, isTestFunctionChain } from '../../../../test-quality/test-calls.mts';
import { ancestorsOf, descendantsOf, handedOver, referencesTo, rootName } from './flow.mts';
import { chained, polled, waited } from './waiting.mts';
import { isPromiseExecutorSleep, isSetTimeout, isTickFlush, resolverName } from './waits.mts';

const LIBRARY_SLEEP =
  /^(?:sleep|delay|pause)(?:_?(?:ms|Ms|Millis|Milliseconds|Sec|Secs|Seconds))?$/u;

type Sleeps = {
  readonly context: SourceContext;
  readonly timerPromises: ModuleBindings;
};

function ofLibrary(context: SourceContext, callee: TSESTree.Node): boolean {
  const receivers = chainOf<TSESTree.Node>(callee, (link) =>
    link.type === AST_NODE_TYPES.MemberExpression ? link.object : undefined,
  );
  const root = lastOf(receivers, callee);
  if (root.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  return (
    root.name === 'Bun' ||
    (findVariable(context, root, root.name)?.defs ?? []).some(
      (definition) => definition.type === TSESLint.Scope.DefinitionType.ImportBinding,
    )
  );
}

function namesASleep(context: SourceContext, callee: TSESTree.Node): boolean {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return LIBRARY_SLEEP.test(callee.name);
  }
  const name = memberName(callee) ?? '';
  return LIBRARY_SLEEP.test(name) && !name.startsWith('pause') && ofLibrary(context, callee);
}

export function isLibrarySleep(context: SourceContext, node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression || node.arguments.length !== 1) {
    return false;
  }
  const { callee } = node;
  return (
    namesASleep(context, callee) &&
    (constantNumber(context, node.arguments[0]) ?? 0) > 0 &&
    resolveFunction(context, callee) === undefined
  );
}

function isArrowBody(value: TSESTree.Node, parent?: TSESTree.Node): boolean {
  return parent?.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === value;
}

function helperOf(timer: TSESTree.Node): TSESTree.Node | undefined {
  const value = chained(timer);
  const { parent } = value;
  const body = isArrowBody(value, parent);
  if (!body && parent?.type !== AST_NODE_TYPES.ReturnStatement) {
    return undefined;
  }
  const fn = body ? parent : enclosingFunction(value);
  return fn !== undefined && functionBinding(fn) !== undefined ? fn : undefined;
}

function delayParameter(helper: TSESTree.Node, timer: TSESTree.Node): number | undefined {
  const delay = descendantsOf(timer)
    .map((node) =>
      node.type === AST_NODE_TYPES.CallExpression && isSetTimeout(node.callee)
        ? node.arguments[1]
        : undefined,
    )
    .find((argument) => argument !== undefined);
  if (delay?.type !== AST_NODE_TYPES.Identifier || !isFunctionNode(helper)) {
    return undefined;
  }
  const index = helper.params.findIndex((param) => nameOf(param) === delay.name);
  return index === -1 ? undefined : index;
}

function flushesOnly(call: TSESTree.CallExpression, delay?: number): boolean {
  const value = delay === undefined ? undefined : call.arguments[delay];
  return value !== undefined && isTickFlush(value);
}

function waitsForCall(context: SourceContext, reference: TSESTree.Node, delay?: number): boolean {
  const call = reference.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.callee !== reference) {
    return false;
  }
  return (
    !flushesOnly(call, delay) &&
    waited(context, call) &&
    !polled(call) &&
    !handedOver(context, call)
  );
}

function helperAwaited(
  context: SourceContext,
  helper: TSESTree.Node,
  timer: TSESTree.Node,
): boolean {
  const id = functionBinding(helper);
  const delay = delayParameter(helper, timer);
  return (
    id !== undefined &&
    referencesTo(context, id).some((reference) => waitsForCall(context, reference, delay))
  );
}

export function callsTimerHelper(sleeps: Sleeps, node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const helper = resolveFunction(sleeps.context, node.callee);
  return (
    helper !== undefined &&
    descendantsOf(helper).some(
      (inner) =>
        inner.type === AST_NODE_TYPES.NewExpression &&
        isPromiseExecutorSleep(inner, sleeps.timerPromises) &&
        helperOf(inner) === helper,
    )
  );
}

function testCallbackAround(node: TSESTree.Node): TSESTree.Node | undefined {
  return ancestorsOf(node).find(
    (ancestor) =>
      isFunctionNode(ancestor) &&
      ancestor.parent.type === AST_NODE_TYPES.CallExpression &&
      isTestFunctionChain(ancestor.parent.callee),
  );
}

function doneParameter(node: TSESTree.Node): string | undefined {
  const callback = testCallbackAround(node);
  const last = isFunctionNode(callback) ? callback.params.at(-1) : undefined;
  return last === undefined ? undefined : nameOf(last);
}

function failsOrChecks(node: TSESTree.Node, done: string): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  if (memberName(node.callee) === 'fail') {
    return false;
  }
  const name = rootName(node.callee);
  return name === 'expect' || name === 'assert' || (name === done && node.arguments.length === 0);
}

function timerCanCheck(node: TSESTree.CallExpression): boolean {
  if (!isSetTimeout(node.callee) || isTickFlush(node.arguments[1])) {
    return false;
  }
  return !ancestorsOf(node).some((ancestor) => ancestor.type === AST_NODE_TYPES.NewExpression);
}

function checksInATimer(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression || !timerCanCheck(node)) {
    return false;
  }
  const done = doneParameter(node);
  if (done === undefined) {
    return false;
  }
  const [callback] = node.arguments;
  if (callback !== undefined && nameOf(callback) === done) {
    return true;
  }
  return isFunctionNode(callback) && descendantsOf(callback).some((n) => failsOrChecks(n, done));
}

export function fakesTimers(program: TSESTree.Program): boolean {
  return descendantsOf(program).some(fakesTimer);
}

function coversTimeouts(method: TSESTree.Node): boolean {
  const call = method.parent?.type === AST_NODE_TYPES.CallExpression ? method.parent : undefined;
  const listed = (call === undefined ? [] : descendantsOf(call))
    .flatMap((node) => (node.type === AST_NODE_TYPES.ArrayExpression ? node.elements : []))
    .flatMap((element) =>
      element?.type === AST_NODE_TYPES.Literal && typeof element.value === 'string'
        ? [element.value]
        : [],
    );
  return listed.length === 0 || listed.includes('setTimeout');
}

function fakesTimer(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.MemberExpression) {
    return false;
  }
  const name = memberName(node);
  if (name === 'install') {
    const object = nameOf(node.object);
    return ['FakeTimers', 'fakeTimers'].some((timers) => timers === object);
  }
  const enabled = name === 'enable' && node.object.type === AST_NODE_TYPES.MemberExpression;
  const faked = name === 'useFakeTimers' || (enabled && memberName(node.object) === 'timers');
  return faked && coversTimeouts(node);
}

function resolvesWithValue(timer: TSESTree.NewExpression): boolean {
  const resolve = resolverName(timer);
  return descendantsOf(timer).some(
    (node) =>
      node.type === AST_NODE_TYPES.CallExpression &&
      node.arguments.length > 0 &&
      nameOf(node.callee) === resolve,
  );
}

function isBlind(sleeps: Sleeps, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return isPromiseExecutorSleep(node, sleeps.timerPromises) && !resolvesWithValue(node);
  }
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    (isLibrarySleep(sleeps.context, node) ||
      (isPromiseExecutorSleep(node, sleeps.timerPromises) &&
        (constantNumber(sleeps.context, node.arguments[0]) ?? 0) > 0))
  );
}

function isUnawaitedForm(sleeps: Sleeps, node: TSESTree.Node): boolean {
  const { context } = sleeps;
  if (checksInATimer(node)) {
    return !handedOver(context, node);
  }
  if (!isBlind(sleeps, node)) {
    return false;
  }
  const helper = helperOf(node);
  if (helper !== undefined) {
    return helperAwaited(context, helper, node);
  }
  return (
    node.parent?.type !== AST_NODE_TYPES.AwaitExpression &&
    waited(context, node) &&
    !handedOver(context, node) &&
    !callsTimerHelper(sleeps, node)
  );
}

export function otherForms(sleeps: Sleeps, program: TSESTree.Program): TSESTree.Node[] {
  return fakesTimers(program)
    ? []
    : descendantsOf(program).filter((node) => isUnawaitedForm(sleeps, node));
}
