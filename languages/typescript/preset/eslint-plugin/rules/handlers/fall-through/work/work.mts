import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { inside, syntaxChildren } from '../../../decided/syntax.mts';
import { enclosingFunction, isFunction } from '../../../typed/syntax-views.mts';
import { isAnyAnswer, settledPlace, type Answer } from '../answers/answers.mts';
import { continuationOwner } from '../answers/continuation.mts';
import { onlyCloses } from '../answers/response.mts';
import { verdictOf } from '../conditions.mts';
import {
  bare,
  definitionOf,
  isDelete,
  objectOf,
  parameterOf,
  rootOf,
  shownText,
  type File,
} from '../file-view.mts';
import type { State } from '../run/state.mts';
import { isOverNothing } from './empty.mts';
import { isQuiet, isValue } from './quiet.mts';

const { DefinitionType } = TSESLint.Scope;
const FAILS = 'fails';
const THROWS_ON_NOTHING = new Set(['JSON.parse', 'Buffer.from']);
const SWITCHED = new Set(['true', 'false']);
const ALWAYS_WORK = new Set<string>([
  AST_NODE_TYPES.TaggedTemplateExpression,
  AST_NODE_TYPES.ImportExpression,
  AST_NODE_TYPES.YieldExpression,
]);

export type Look = { readonly file: File; readonly answer: Answer; readonly state: State };

export function awaits(expression: TSESTree.Node): boolean {
  return [...inside(expression)].some(({ type }) => type === AST_NODE_TYPES.AwaitExpression);
}

function chosenOf({ file, state }: Look, node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    const verdict = verdictOf(file, node.test, state);
    return [
      node.test,
      ...(verdict === FAILS ? [] : [node.consequent]),
      ...(verdict === 'holds' ? [] : [node.alternate]),
    ];
  }
  if (node.type !== AST_NODE_TYPES.LogicalExpression || node.operator === '??') {
    return syntaxChildren(node);
  }
  const isDone = verdictOf(file, node.left, state) === (node.operator === '||' ? 'holds' : FAILS);
  return isDone ? [node.left] : [node.left, node.right];
}

function endsStep({ file, answer, state }: Look, call: TSESTree.CallExpression): boolean {
  const { callee } = call;
  const [error, ...others] = call.arguments;
  return (
    answer.channel === 'response' &&
    callee.type === AST_NODE_TYPES.Identifier &&
    callee.name !== 'next' &&
    continuationOwner(file, callee) !== undefined &&
    error?.type === AST_NODE_TYPES.Identifier &&
    others.length === 0 &&
    verdictOf(file, error, state) === FAILS
  );
}

export function answersAgain(look: Look, node: TSESTree.Node): boolean {
  if (isFunction(node)) {
    return false;
  }
  return (
    (isAnyAnswer(look.file, node) &&
      !(
        node.type === AST_NODE_TYPES.CallExpression &&
        (onlyCloses(look.file, node) || endsStep(look, node))
      )) ||
    chosenOf(look, node).some((child) => answersAgain(look, child))
  );
}

function isLocal(file: File, name: TSESTree.Node): boolean {
  const definition = definitionOf(file, name);
  if (definition === undefined || definition.type === DefinitionType.ImportBinding) {
    return false;
  }
  const declared = parameterOf(file, name) ?? enclosingFunction(definition.name);
  return declared === enclosingFunction(name);
}

function memberOutlives(file: File, target: TSESTree.MemberExpression): boolean {
  const root = rootOf(target);
  if (root.type === AST_NODE_TYPES.Identifier) {
    return !isLocal(file, root) || parameterOf(file, root) !== undefined;
  }
  return root.type === AST_NODE_TYPES.ThisExpression || !target.computed;
}

function outlives(file: File, written: TSESTree.Node, value: TSESTree.Node | undefined): boolean {
  const target = bare(written);
  if (target.type === AST_NODE_TYPES.MemberExpression) {
    return memberOutlives(file, target);
  }
  const isSwitch = value !== undefined && SWITCHED.has(shownText(file, value));
  return target.type === AST_NODE_TYPES.Identifier && !isSwitch && !isLocal(file, target);
}

function isAbsent({ state }: Look, node: TSESTree.Node | undefined): boolean {
  return node?.type === AST_NODE_TYPES.Identifier && state.absent.has(node.name);
}

function throwsHere(look: Look, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return !node.optional && isAbsent(look, bare(node.object));
  }
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const [first] = node.arguments;
  return (
    THROWS_ON_NOTHING.has(shownText(look.file, node.callee)) && isAbsent(look, first && bare(first))
  );
}

function throwsOnMissing(look: Look, node: TSESTree.Node): boolean {
  return (
    !isFunction(node) &&
    (throwsHere(look, node) || chosenOf(look, node).some((child) => throwsOnMissing(look, child)))
  );
}

function callWorks(look: Look, call: TSESTree.CallExpression): boolean {
  const { file, answer } = look;
  const given = call.arguments;
  if (settledPlace(file, call.callee) !== undefined) {
    return answer.channel === 'rejection'
      ? given.some((argument) => throwsOnMissing(look, argument))
      : given.some((argument) => hasWork(look, argument));
  }
  if (endsStep(look, call) || isOverNothing(file, call, look.state)) {
    return false;
  }
  if (isQuiet(file, call)) {
    return given.some(awaits);
  }
  if (!isValue(file, call)) {
    return true;
  }
  const object = objectOf(call.callee);
  return [...given, ...(object === undefined ? [] : [object])].some((part) => hasWork(look, part));
}

function changesMore({ file }: Look, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return outlives(file, node.left, node.right);
  }
  return (
    (node.type === AST_NODE_TYPES.UpdateExpression || isDelete(node)) &&
    outlives(file, node.argument, undefined)
  );
}

function awaitedWorks(look: Look, { argument }: TSESTree.AwaitExpression): boolean {
  const awaited = bare(argument);
  return awaited.type !== AST_NODE_TYPES.CallExpression || hasWork(look, awaited);
}

export function hasWork(look: Look, node: TSESTree.Node): boolean {
  if (isFunction(node)) {
    return false;
  }
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return awaitedWorks(look, node);
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return callWorks(look, node);
  }
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return !isValue(look.file, node) || node.arguments.some((part) => hasWork(look, part));
  }
  return (
    ALWAYS_WORK.has(node.type) ||
    changesMore(look, node) ||
    chosenOf(look, node).some((child) => hasWork(look, child))
  );
}
