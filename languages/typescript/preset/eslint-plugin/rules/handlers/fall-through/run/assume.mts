import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isIdentifierNamed, nameOf } from '../../../typed/node-views.mts';
import type { FunctionNode } from '../../../typed/syntax-views.mts';
import { isErrorName } from '../answers/errors.mts';
import { saysAnswered } from '../answers/flags.mts';
import { conditionFact, matchFact, settledBy, verdictOf } from '../conditions.mts';
import {
  calledBy,
  definitionOf,
  namedMember,
  parameterOf,
  setBy,
  subtree,
  writtenIn,
  type File,
} from '../file-view.mts';
import { triesToAnswer, type Answer } from '../answers/answers.mts';
import { forget, handed, learn, opposite, type State } from './state.mts';

type States = readonly State[];
type Entry = { readonly switchCase: TSESTree.SwitchCase; readonly state: State };
type Walk = { readonly entered: readonly Entry[]; readonly left: State | undefined };
type CaseEntry = { readonly switchCase: TSESTree.SwitchCase; readonly states: States };

const { DefinitionType } = TSESLint.Scope;
const WITH_TEXT_ON_FAILURE = new Set<string | undefined>(['exec', 'execFile']);

function isBound(node: TSESTree.Node): node is TSESTree.Identifier {
  const { parent } = node;
  const isKey =
    parent?.type === AST_NODE_TYPES.Property && parent.key === node && !parent.shorthand;
  return node.type === AST_NODE_TYPES.Identifier && !isKey;
}

function besideParameter(fn: FunctionNode, name: string): string[] {
  const callee = calledBy(fn);
  const called = namedMember(callee) ?? nameOf(callee);
  const [first, ...others] = fn.params;
  const isFirst = first?.type === AST_NODE_TYPES.Identifier && first.name === name;
  return isFirst && !WITH_TEXT_ON_FAILURE.has(called)
    ? others.flatMap((param) => nameOf(param) ?? [])
    : [];
}

function besideError(file: File, error: TSESTree.Identifier): string[] {
  const fn = parameterOf(file, error);
  if (fn !== undefined) {
    return besideParameter(fn, error.name);
  }
  const definition = definitionOf(file, error);
  if (definition?.type !== DefinitionType.Variable) {
    return [];
  }
  const { id } = definition.node;
  return id.type === AST_NODE_TYPES.Identifier
    ? []
    : subtree(id)
        .filter(isBound)
        .map(({ name }) => name)
        .filter((name) => name !== error.name);
}

function withoutResults(file: File, state: State, error: TSESTree.Identifier): State {
  const beside = besideError(file, error);
  if (beside.length === 0 || verdictOf(file, error, state) !== 'holds') {
    return state;
  }
  const missing = new Set([...state.missing, ...beside]);
  return parameterOf(file, error) === undefined
    ? { ...state, missing }
    : { ...state, missing, absent: new Set([...state.absent, ...beside]) };
}

function hasNoCallback(
  file: File,
  test: TSESTree.Node,
  { state, answer }: { readonly state: State; readonly answer: Answer },
): boolean {
  return (
    answer.channel === 'continuation' &&
    subtree(test).some(
      (node) =>
        isIdentifierNamed(node, answer.name) &&
        parameterOf(file, node) !== undefined &&
        verdictOf(file, node, state) === 'fails',
    )
  );
}

export function assume(
  file: File,
  test: TSESTree.Node,
  known: { readonly holds: boolean; readonly state: State; readonly answer: Answer },
): State {
  const errors = subtree(test).flatMap((node) =>
    node.type === AST_NODE_TYPES.Identifier && isErrorName(node.name) ? [node] : [],
  );
  const learned = learn(known.state, conditionFact(file, test, known));
  const isGone = learned.stage === 'open' && saysAnswered(file, test, known.holds);
  const isDone = isGone || hasNoCallback(file, test, { state: learned, answer: known.answer });
  return errors.reduce(
    (state, error) => withoutResults(file, state, error),
    isDone ? { ...learned, stage: 'answered' } : learned,
  );
}

export function intoCaught(file: File, statement: TSESTree.TryStatement, states: States): States {
  const caught = intoHandler(file, statement, states);
  return triesToAnswer(file, statement.block) ? handed(caught) : caught;
}

export function intoHandler(file: File, { block }: TSESTree.TryStatement, states: States): States {
  const written = writtenIn(file, block);
  const unset = setBy(file, block);
  return states.map((state) => {
    const kept = forget(state, written);
    return { ...kept, missing: new Set([...kept.missing, ...unset]) };
  });
}

function enterCases(
  file: File,
  { discriminant, cases }: TSESTree.SwitchStatement,
  start: State,
): Walk {
  const entered: Entry[] = [];
  let rest: State | undefined = start;
  for (const switchCase of cases) {
    if (switchCase.test === null || rest === undefined) {
      continue;
    }
    const same = matchFact(file, { left: discriminant, right: switchCase.test }, rest);
    const verdict = settledBy(file, same, rest);
    entered.push(...(verdict === 'fails' ? [] : [{ switchCase, state: learn(rest, same) }]));
    rest = verdict === 'holds' ? undefined : learn(rest, opposite(same));
  }
  return { entered, left: rest };
}

export function caseEntries(
  file: File,
  statement: TSESTree.SwitchStatement,
  states: States,
): { readonly entries: readonly CaseEntry[]; readonly left: States } {
  const walks = states.map((state) => enterCases(file, statement, state));
  const left = walks.flatMap((walk) => walk.left ?? []);
  const entered = Map.groupBy(
    walks.flatMap((walk) => walk.entered),
    ({ switchCase }) => switchCase,
  );
  const entries = statement.cases.map((switchCase) => ({
    switchCase,
    states:
      switchCase.test === null ? left : (entered.get(switchCase) ?? []).map(({ state }) => state),
  }));
  const hasDefault = statement.cases.some(({ test }) => test === null);
  return { entries, left: hasDefault ? [] : left };
}
