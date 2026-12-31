import { memo } from './typed/memo.mts';
import { relevantFacts } from '../../logic/sync/solve-facts.mts';
import { solverBudget } from '../../logic/sync/budget.mts';
import { key } from '../../logic/terms.mts';
import { nodesOf, present } from '../../near-duplicates/tree/nodes.mts';
import { afterEffects } from './effect-merge.mts';
import { conditionTerm, effectsOf, fact, mutableNames, namesOf } from './facts.mts';
import { conditionChecks } from './flow.mts';
import { enumConstants } from './flow/arms/arms.mts';
import { withValueEquality } from './flow/values/equals.mts';
import { lambdaStatements } from './flow/nested.mts';
import { chainOperands, factsAtEnd, isChain, sitesIn } from './flow/sites.mts';
import { stableNames } from './flow/stability.mts';
import { declaredTypes } from './models/types.mts';
import { shadowedNames } from './predicate-reading/shadowing.mts';
import { integerNames, parametersOf } from './slips/declared-names.mts';
import { probeSlips } from './slips/probe.mts';
import { appendAll } from '../../lists/lists.mts';
import { numberOr } from '../../values/readers.mts';
import type { Term } from '../../logic/typed/term-types.mts';
import type {
  Check,
  SlipOptions,
  Fact,
  Flow,
  FlowNode,
  FlowScope,
  Scan,
  Site,
  Slip,
} from './typed/decided-types.mts';

const NO_TERM: Term = { kind: 'none', value: undefined, children: [], range: undefined };

function armFacts(scan: Scan, earlier: readonly FlowNode[] = []): Fact[] {
  let facts: Fact[] = [];
  for (const arm of earlier) {
    const reason = `an earlier arm takes \`${arm.text ?? 'its condition'}\` (line ${String(arm.start)})`;
    const known = fact(arm, scan.scope, { holds: false, reason });
    const effects = effectsOf([arm], scan.flow);
    facts = afterEffects(
      [...facts, ...(known === undefined ? [] : [known])],
      effects,
      scan.flow.mutable,
    );
  }
  return facts;
}

function collectSlips(scan: Scan, root: FlowNode, facts: readonly Fact[]): void {
  appendAll(scan.slips, probeSlips(scan, root, relevantFacts(facts, namesOf(root))));
}

function operandFact(scan: Scan, chain: FlowNode, operand: FlowNode): Fact[] {
  const reason = `\`${operand.text ?? 'the operand before it'}\` comes first in the same \`${String(chain.value)}\``;
  const known = fact(operand, scan.scope, { holds: chain.value === '&&', reason });
  return known === undefined ? [] : [known];
}

function checkChain(scan: Scan, node: FlowNode, facts: readonly Fact[]): void {
  collectSlips(scan, node, factsAtEnd(node, facts, scan.flow));
  if (!isChain(node)) {
    return;
  }
  let left = facts;
  const repeated = new Set<string>();
  for (const operand of chainOperands(node)) {
    const operandKey = key(conditionTerm(operand, scan.scope) ?? NO_TERM);
    if (!repeated.has(operandKey)) {
      collectSlips(scan, operand, factsAtEnd(operand, left, scan.flow));
    }
    repeated.add(operandKey);
    const effects = effectsOf([operand], scan.flow);
    left = afterEffects([...left, ...operandFact(scan, node, operand)], effects, scan.flow.mutable);
  }
}

function unitChecks(tree: FlowNode, flow: Flow): Check[] {
  const root = tree.children.find((child) => child.kind === 'block');
  const checks = conditionChecks(root?.children ?? [], flow);
  for (const lambda of nodesOf(tree).filter((node) => node.kind === 'lambda')) {
    if (!flow.seen.has(lambda)) {
      flow.seen.add(lambda);
      appendAll(checks, conditionChecks(lambdaStatements(lambda), flow));
    }
  }
  return checks;
}

function scopeOf(source: FlowNode, options: SlipOptions): FlowScope {
  const types = declaredTypes(source);
  return {
    integers: integerNames(source),
    looseBooleans: options.looseBooleans,
    unbounded: options.unbounded,
    kotlin: options.kotlin,
    references: options.references,
    shadowed: new Set([...shadowedNames(source), ...(options.defined ?? [])]),
    go: options.go,
    remainders: options.remainders,
    types,
    enums: enumConstants(source, types),
  };
}

function flowOf(tree: FlowNode, scope: FlowScope): Flow {
  const stable = stableNames(tree);
  const mutable = new Set([...mutableNames(tree)].filter((name) => !stable.has(name)));
  return { scope, mutable, effects: memo(), views: memo(), stable, seen: new WeakSet() };
}

function checkedSites(found: Check, flow: Flow): Site[] {
  return found.condition === undefined
    ? sitesIn(present(found.expression), flow)
    : [{ node: found.condition, extra: [] }];
}

function checkFound(scan: Scan, found: Check): void {
  if (found.expression !== undefined) {
    collectSlips(scan, found.expression, found.facts);
  }
  for (const site of checkedSites(found, scan.flow)) {
    const known = [...found.facts, ...armFacts(scan, site.earlier), ...site.extra];
    checkChain(scan, site.node, known);
  }
}

function byStart(left: Slip, right: Slip): number {
  return numberOr(left.node.start, Number.NaN) - numberOr(right.node.start, Number.NaN);
}

export function slipsIn(source: FlowNode, options: SlipOptions): Slip[] {
  const scope = scopeOf(source, options);
  const tree = withValueEquality(source, scope);
  const flow = flowOf(tree, scope);
  const scan: Scan = {
    scope,
    flow,
    unitName: options.unitName ?? '',
    slips: [],
    probed: memo(),
    solver: options.solver ?? solverBudget(),
    parameters: parametersOf(tree),
  };
  for (const found of unitChecks(tree, flow)) {
    checkFound(scan, found);
  }
  return scan.slips.toSorted(byStart);
}
