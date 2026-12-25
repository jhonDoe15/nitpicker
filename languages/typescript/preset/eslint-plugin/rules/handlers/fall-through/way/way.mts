import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { writtenIn } from '../file-view.mts';
import { caseEntries, intoHandler } from '../run/assume.mts';
import { afterLabel, flowTo, joined, type Exit, type Flow } from '../run/flow.mts';
import { forgetAll, pass, split, type Run } from '../run/run.mts';
import type { State } from '../run/state.mts';
import { isLoop } from '../../../decided/statement-flow.mts';
import { afterLoop, afterSwitch, runFinally, runList } from '../run/statements.mts';

type States = readonly State[];

function around(node: TSESTree.Node): TSESTree.Node[] {
  const ancestors = ancestorsOf(node);
  const end = ancestors.findIndex(
    (parent) => isFunction(parent) || parent.type === AST_NODE_TYPES.Program,
  );
  return ancestors.slice(0, end);
}

function before(list: readonly TSESTree.Node[], inner: TSESTree.Node): readonly TSESTree.Node[] {
  return list.slice(0, list.indexOf(inner));
}

function after(list: readonly TSESTree.Node[], link: TSESTree.Node): readonly TSESTree.Node[] {
  return list.slice(list.indexOf(link) + 1);
}

function descendOther(run: Run, inner: TSESTree.Node, states: States): States {
  const holder = inner.parent;
  if (holder?.type === AST_NODE_TYPES.TryStatement && holder.handler === inner) {
    return intoHandler(run.file, holder, states);
  }
  return holder !== undefined && isLoop(holder)
    ? forgetAll(states, writtenIn(run.file, holder))
    : states;
}

function descendInto(run: Run, inner: TSESTree.Node, states: States): States {
  const holder = inner.parent;
  if (holder?.type === AST_NODE_TYPES.IfStatement) {
    const { test, consequent } = holder;
    const sides = split(run, { statement: holder, test }, pass(run, test, states));
    return consequent === inner ? sides.held : sides.failed;
  }
  if (holder?.type === AST_NODE_TYPES.SwitchStatement) {
    return caseEntries(run.file, holder, states)
      .entries.filter(({ switchCase }) => switchCase === inner)
      .flatMap((entry) => entry.states);
  }
  return descendOther(run, inner, states);
}

function descend(run: Run, inner: TSESTree.Node, states: States): States {
  const holder = inner.parent;
  if (holder?.type === AST_NODE_TYPES.BlockStatement) {
    return runList(run, before(holder.body, inner), states).next;
  }
  return holder?.type === AST_NODE_TYPES.SwitchCase
    ? runList(run, before(holder.consequent, inner), states).next
    : descendInto(run, inner, states);
}

export function arrive(run: Run, target: TSESTree.Node, start: States): States {
  const inners = [target, ...around(target)].slice(0, -1).toReversed();
  const states = inners.reduce((reached, inner) => descend(run, inner, reached), start);
  return states.length === 0 ? start : states;
}

function goOn(run: Run, statements: readonly TSESTree.Node[], flow: Flow): Flow {
  return joined(flow, runList(run, statements, flow.next));
}

function followOut(run: Run, holder: TSESTree.Node, flow: Flow): Flow {
  if (holder.type === AST_NODE_TYPES.TryStatement) {
    return runFinally(run, holder, flow);
  }
  if (holder.type === AST_NODE_TYPES.LabeledStatement) {
    return afterLabel(holder, flow);
  }
  return isLoop(holder) ? afterLoop(run, holder, flow) : flow;
}

function follow(
  run: Run,
  { holder, link }: { readonly holder: TSESTree.Node; readonly link: TSESTree.Node },
  flow: Flow,
): Flow {
  if (holder.type === AST_NODE_TYPES.BlockStatement || holder.type === AST_NODE_TYPES.Program) {
    return goOn(run, after(holder.body, link), flow);
  }
  if (holder.type === AST_NODE_TYPES.SwitchCase) {
    return goOn(run, after(holder.consequent, link), flow);
  }
  if (holder.type === AST_NODE_TYPES.SwitchStatement) {
    const later = holder.cases.slice(holder.cases.findIndex((other) => other === link) + 1);
    const left = later.reduce((reached, { consequent }) => goOn(run, consequent, reached), flow);
    return afterSwitch(holder, left);
  }
  const isFinalizer = holder.type === AST_NODE_TYPES.TryStatement && holder.finalizer === link;
  return isFinalizer ? flow : followOut(run, holder, flow);
}

export function climb(run: Run, from: TSESTree.Node, states: States): readonly Exit[] {
  let flow = flowTo(states);
  let link = from;
  run.isCounting ||= run.branch.node === from;
  for (const holder of ancestorsOf(from)) {
    if (isFunction(link)) {
      break;
    }
    run.isCounting ||= link === run.branch.arm;
    flow = follow(run, { holder, link }, flow);
    link = holder;
  }
  return [...flow.exits, ...flow.next.map((state) => ({ state, value: undefined }))];
}
