import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { ancestorsOf, contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import {
  innermostRepeat,
  invariantIn,
  runsOnOneValue,
} from '../../../repeated-work/support/loop-invariance.mts';
import { isPlainPath, pathRoot } from '../../../repeated-work/support/plain-paths.mts';
import { functionBinding, type FileContext } from '../../../typed/node-views.mts';
import { isFunction, type FunctionNode } from '../../../typed/syntax-views.mts';
import { isShortList } from '../receivers/written/short-lists.mts';
import { callbackRole, calledMember, outerOf } from '../repeated-runs.mts';
import { iteratesFixedList } from '../scans/fixed-repeats.mts';
import { runsOnce } from '../scans/repetition.mts';
import { changesWithin } from './changes.mts';
import { inputsOf, type Inputs } from './inputs.mts';
import { isMemberRead, isPolling } from './reads.mts';

type Caller = { readonly fn: FunctionNode; readonly inputs: Inputs };
type Passed = {
  readonly call: TSESTree.CallExpression;
  readonly given: readonly TSESTree.Node[];
};

const MAX_CALLERS = 20;

function runsLater(node: TSESTree.Node): boolean {
  return isFunction(node) && callbackRole(node) !== 'callback' && !runsOnOneValue(node);
}

function holderOf(node: TSESTree.Node): TSESTree.Node {
  return ancestorsOf(node).reduce(
    (holder, ancestor) => (runsLater(holder) ? holder : ancestor),
    node,
  );
}

function openRepeats(module: FileContext, node: TSESTree.Node): TSESTree.Node[] {
  return chainOf(innermostRepeat(node), (repeat) => innermostRepeat(repeat.node))
    .map((repeat) => repeat.node)
    .filter((repeat) => !iteratesFixedList(module, repeat));
}

function staysIn(module: FileContext, value: TSESTree.Node, repeat: TSESTree.Node): boolean {
  const root = pathRoot(value);
  return (
    isPlainPath(value) &&
    root.type === AST_NODE_TYPES.Identifier &&
    !(isPolling(repeat) && isMemberRead(root)) &&
    invariantIn(module.sourceCode, value, repeat) &&
    !changesWithin(module, root, repeat)
  );
}

function repeatsInPlace(module: FileContext, node: TSESTree.Node, given: TSESTree.Node): boolean {
  return openRepeats(module, node).some(
    (repeat) =>
      inputsOf(module, repeat, [given])?.parameters.size === 0 && !runsOnce(node, holderOf(repeat)),
  );
}

function isSamePerItem(module: FileContext, { call, given }: Passed, { around }: Inputs): boolean {
  return openRepeats(module, call).some(
    (repeat) =>
      given.every((value) => staysIn(module, value, repeat)) &&
      !around.some((name) => contains(repeat, name)) &&
      !runsOnce(call, holderOf(repeat)),
  );
}

function usesOf(module: FileContext, fn: FunctionNode): TSESTree.Node[] {
  const name = functionBinding(outerOf(fn));
  const references = (name && variableNamed(module.sourceCode, name)?.references) ?? [];
  return references
    .map(({ identifier }) => identifier)
    .filter((used) => used !== name && !contains(fn, used));
}

function iteratesWith(module: FileContext, used: TSESTree.Node): boolean {
  const { parent } = used;
  const member =
    parent?.type === AST_NODE_TYPES.CallExpression && callbackRole(used) === 'callback'
      ? calledMember(parent)
      : undefined;
  return member !== undefined && !isShortList(module, member.object);
}

function passedAt(used: TSESTree.Node, { parameters }: Inputs): Passed | undefined {
  const call = used.parent;
  if (
    call?.type !== AST_NODE_TYPES.CallExpression ||
    call.callee !== used ||
    call.arguments.some(({ type }) => type === AST_NODE_TYPES.SpreadElement)
  ) {
    return undefined;
  }
  const given = [...parameters].map((index) => call.arguments[index]);
  const known = given.filter((argument) => argument !== undefined);
  return known.length === given.length ? { call, given: known } : undefined;
}

function callersOf(module: FileContext, { fn, inputs }: Caller): Caller[] {
  return usesOf(module, fn).flatMap((used) => {
    const passed = passedAt(used, inputs);
    const caller = passed && ancestorsOf(passed.call).find((ancestor) => isFunction(ancestor));
    if (
      passed === undefined ||
      caller === undefined ||
      inputs.around.some((name) => contains(caller, name))
    ) {
      return [];
    }
    const outer = inputsOf(module, caller, passed.given);
    return outer === undefined
      ? []
      : [{ fn: caller, inputs: { ...outer, around: [...outer.around, ...inputs.around] } }];
  });
}

function isRepeatedByCaller(module: FileContext, { fn, inputs }: Caller): boolean {
  return usesOf(module, fn).some((used) => {
    const passed = passedAt(used, inputs);
    return (
      (inputs.parameters.size === 0 && iteratesWith(module, used)) ||
      (passed !== undefined && isSamePerItem(module, passed, inputs))
    );
  });
}

function remember(callers: Map<FunctionNode, Caller>, caller: Caller): void {
  if (callers.size < MAX_CALLERS && !callers.has(caller.fn)) {
    callers.set(caller.fn, caller);
  }
}

function isCalledPerItem(module: FileContext, fn: FunctionNode, given: TSESTree.Node): boolean {
  const inputs = inputsOf(module, fn, [given]);
  const callers = new Map(inputs && [[fn, { fn, inputs }]]);
  for (const caller of callers.values()) {
    if (isRepeatedByCaller(module, caller)) {
      return true;
    }
    for (const outer of callersOf(module, caller)) {
      remember(callers, outer);
    }
  }
  return false;
}

export function isBuiltPerItem(
  module: FileContext,
  node: TSESTree.Node,
  given: TSESTree.Node,
): boolean {
  const fn = ancestorsOf(node).find((ancestor) => isFunction(ancestor));
  return (
    repeatsInPlace(module, node, given) || (fn !== undefined && isCalledPerItem(module, fn, given))
  );
}
