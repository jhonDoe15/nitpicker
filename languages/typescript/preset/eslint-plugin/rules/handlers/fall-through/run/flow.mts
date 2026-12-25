import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../typed/node-views.mts';
import type { State } from './state.mts';

type States = readonly State[];
export type Jump = {
  readonly breaks: boolean;
  readonly label: string | undefined;
  readonly state: State;
};
export type Exit = { readonly state: State; readonly value: TSESTree.Node | undefined };
export type Flow = {
  readonly next: States;
  readonly jumps: readonly Jump[];
  readonly exits: readonly Exit[];
};
type Jumping = TSESTree.BreakStatement | TSESTree.ContinueStatement;

export const NOWHERE: Flow = { next: [], jumps: [], exits: [] };

export function flowTo(next: States): Flow {
  return { ...NOWHERE, next };
}

export function joined(flow: Flow, later: Flow): Flow {
  return {
    next: later.next,
    jumps: [...flow.jumps, ...later.jumps],
    exits: [...flow.exits, ...later.exits],
  };
}

export function jumpFlow(statement: Jumping, states: States): Flow {
  const breaks = statement.type === AST_NODE_TYPES.BreakStatement;
  const label = nameOf(statement.label);
  return { ...NOWHERE, jumps: states.map((state) => ({ breaks, label, state })) };
}

function labelOf({ parent }: TSESTree.Node): string | undefined {
  return parent?.type === AST_NODE_TYPES.LabeledStatement ? parent.label.name : undefined;
}

function isOwn(jump: Jump, node: TSESTree.Node): boolean {
  return jump.label === undefined || jump.label === labelOf(node);
}

export function caughtJumps(node: TSESTree.Node, { jumps }: Flow, breaks: boolean): Jump[] {
  return jumps.filter((jump) => jump.breaks === breaks && isOwn(jump, node));
}

export function withoutJumps(flow: Flow, caught: readonly Jump[]): Flow {
  return { ...flow, jumps: flow.jumps.filter((jump) => !caught.includes(jump)) };
}

export function statesOf(jumps: readonly Jump[]): States {
  return jumps.map(({ state }) => state);
}

export function afterLabel(statement: TSESTree.LabeledStatement, flow: Flow): Flow {
  const caught = flow.jumps.filter(({ label }) => label === statement.label.name);
  return { ...withoutJumps(flow, caught), next: [...flow.next, ...statesOf(caught)] };
}
