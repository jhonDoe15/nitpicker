import type { Case, Judgements, Proof, Spot, Verdict } from './manifest.mts';
import type { Finding, Observation } from './observe.mts';
import { sha256 } from './sources.mts';

export type Keyed = Finding & { readonly key: string };

type Judged = {
  readonly key: string;
  readonly rule: string;
  readonly file: string;
  readonly line: number;
  readonly message: string;
  readonly verdict: Verdict | 'unjudged';
};

export type CaseRun = {
  readonly one: Case;
  readonly before: readonly Keyed[];
  readonly after: readonly Keyed[];
  readonly others: readonly Keyed[];
  readonly unread: readonly string[];
};

type Answer = 'yes' | 'no' | 'not-asked';

type CaseEvidence = {
  readonly name: string;
  readonly kind: Case['kind'];
  readonly total: number;
  readonly findings: readonly Judged[];
  readonly after: readonly Judged[];
  readonly today: readonly Judged[];
  readonly caught: Answer;
  readonly newVsToday: Answer;
  readonly silentAfterFix: Answer;
  readonly unread: readonly string[];
};

type Status = 'supported' | 'supported-seeded-only' | 'fact-holds' | 'not-supported';

export type Evidence = {
  readonly id: string;
  readonly comparedWith: string;
  readonly status: Status;
  readonly reasons: readonly string[];
  readonly counts: Readonly<Record<Verdict | 'unjudged', number>>;
  readonly missed: readonly string[];
  readonly cases: readonly CaseEvidence[];
};

const JUDGED_PER_CASE = 30;
const KEY_LENGTH = 12;
const OWN: readonly Verdict[] = ['true', 'false', 'debatable'];
const APPEARED: readonly Verdict[] = ['other', 'same', 'false', 'debatable'];
const TODAY: readonly Verdict[] = ['same', 'unrelated'];

function compare(first: string, second: string): number {
  if (first === second) {
    return 0;
  }
  return first < second ? -1 : 1;
}

function order(first: Keyed | Judged, second: Keyed | Judged): number {
  return (
    compare(first.file, second.file) ||
    first.line - second.line ||
    compare(first.rule, second.rule) ||
    compare(first.key, second.key)
  );
}

export function keyed(
  observed: Observation,
  lineOf: (file: string, line: number) => string,
): Keyed[] {
  const seen = new Map<string, number>();
  return observed.findings
    .toSorted((first, second) => first.line - second.line || first.column - second.column)
    .map((finding) => {
      const around = [-1, 0, 1].map((offset) =>
        finding.line > 0 ? lineOf(finding.file, finding.line + offset).trim() : '',
      );
      const identity = JSON.stringify([finding.rule, finding.file, ...around]);
      const nth = seen.get(identity) ?? 0;
      seen.set(identity, nth + 1);
      return { ...finding, key: sha256(JSON.stringify([identity, nth])).slice(0, KEY_LENGTH) };
    });
}

export function onSpot(finding: Finding, spots: readonly Spot[]): boolean {
  return spots.some(
    ({ file, lines: [first, last] }) =>
      finding.file === file && finding.line >= first && finding.line <= last,
  );
}

function judgedSample(findings: readonly Keyed[], spots: readonly Spot[]): Keyed[] {
  const required = findings.filter((finding) => onSpot(finding, spots));
  const rest = findings
    .filter((finding) => !onSpot(finding, spots))
    .toSorted((first, second) => compare(first.key, second.key))
    .slice(0, Math.max(0, JUDGED_PER_CASE - required.length));
  return [...required, ...rest].toSorted(order);
}

function judged(judgements: Judgements, allowed: readonly Verdict[], finding: Keyed): Judged {
  const found = judgements[finding.key]?.verdict;
  const verdict = found !== undefined && allowed.includes(found) ? found : 'unjudged';
  const { key, rule, file, line, message } = finding;
  return { key, rule, file, line, message, verdict };
}

function answer(holds: boolean): Answer {
  return holds ? 'yes' : 'no';
}

type Problem = Pick<CaseEvidence, 'after' | 'today' | 'caught' | 'newVsToday' | 'silentAfterFix'>;

function problemOf(run: CaseRun, judgements: Judgements, findings: readonly Judged[]): Problem {
  const beforeKeys = new Set(run.before.map((finding) => finding.key));
  const hitKeys = new Set(
    run.before.filter((finding) => onSpot(finding, run.one.at)).map((finding) => finding.key),
  );
  const stayed = run.after
    .filter((finding) => hitKeys.has(finding.key))
    .map((finding) => judged(judgements, OWN, finding));
  const appeared = run.after
    .filter((finding) => !beforeKeys.has(finding.key))
    .map((finding) => judged(judgements, APPEARED, finding));
  const today = run.others
    .filter((finding) => onSpot(finding, run.one.at))
    .toSorted(order)
    .map((finding) => judged(judgements, TODAY, finding));
  const caught = findings.some((finding) => hitKeys.has(finding.key) && finding.verdict === 'true');
  return {
    after: [...stayed, ...appeared].toSorted(order),
    today,
    caught: answer(caught),
    newVsToday: answer(caught && today.every((finding) => finding.verdict === 'unrelated')),
    silentAfterFix: answer(
      stayed.length === 0 && appeared.every((finding) => finding.verdict === 'other'),
    ),
  };
}

const NOT_ASKED: Answer = 'not-asked';

const NOT_A_PROBLEM: Problem = {
  after: [],
  today: [],
  caught: NOT_ASKED,
  newVsToday: NOT_ASKED,
  silentAfterFix: NOT_ASKED,
};

function caseEvidence(run: CaseRun, judgements: Judgements, fact: boolean): CaseEvidence {
  const { one } = run;
  const findings = judgedSample(run.before, one.at).map((finding) =>
    judged(judgements, OWN, finding),
  );
  const problem = one.kind === 'sample' ? NOT_A_PROBLEM : problemOf(run, judgements, findings);
  return {
    name: one.name,
    kind: one.kind,
    total: run.before.length,
    findings,
    ...problem,
    ...(fact ? { newVsToday: NOT_ASKED } : {}),
    unread: run.unread,
  };
}

function countsOf(cases: readonly CaseEvidence[]): Evidence['counts'] {
  const counts = { true: 0, false: 0, debatable: 0, same: 0, unrelated: 0, other: 0, unjudged: 0 };
  const own = cases.flatMap((one) => [...one.findings, ...one.after]);
  const today = cases.flatMap((one) => one.today);
  for (const list of [own, today]) {
    for (const { verdict } of new Map(list.map((found) => [found.key, found])).values()) {
      counts[verdict] += 1;
    }
  }
  return counts;
}

function caseReasons(one: CaseEvidence): string[] {
  const reasons: string[] = [];
  if (one.silentAfterFix === 'no') {
    reasons.push(`${one.name}: still reported without the problem`);
  }
  if (one.unread.length > 0) {
    reasons.push(`${one.name}: not checked: ${one.unread.join(', ')}`);
  }
  return reasons;
}

function gainReasons(
  fact: boolean,
  cases: readonly CaseEvidence[],
  counts: Evidence['counts'],
): string[] {
  if (fact) {
    return counts.true > 0 ? [] : ['no row is judged true'];
  }
  return cases.some((one) => one.newVsToday === 'yes')
    ? []
    : ["no case shows a problem that today's rules miss"];
}

function reasonsOf(
  fact: boolean,
  cases: readonly CaseEvidence[],
  counts: Evidence['counts'],
): string[] {
  const unjudged =
    counts.unjudged > 0 ? [`${String(counts.unjudged)} findings are not judged`] : [];
  const wrong = counts.false > 0 ? [`${String(counts.false)} findings are false`] : [];
  return [
    ...unjudged,
    ...wrong,
    ...cases.flatMap(caseReasons),
    ...gainReasons(fact, cases, counts),
  ];
}

function comparedWith(proof: Proof): string {
  if (proof.fact) {
    return 'nothing: a fact is checked for wrong rows, not for what it adds';
  }
  const gate =
    proof.gate.length === 0 ? '' : `, and what the gate reports with ${proof.gate.join(', ')}`;
  return `${engineRules(proof)}${gate}`;
}

function engineRules(proof: Proof): string {
  if (proof.runner === 'effects') {
    return 'the other effects rules';
  }
  return proof.language === 'typescript'
    ? 'every other engine rule that needs no types'
    : 'every other engine rule';
}

function statusOf(
  fact: boolean,
  cases: readonly CaseEvidence[],
  reasons: readonly string[],
): Status {
  if (reasons.length > 0) {
    return 'not-supported';
  }
  if (fact) {
    return 'fact-holds';
  }
  const onFix = cases.some((one) => one.kind === 'fix' && one.newVsToday === 'yes');
  return onFix ? 'supported' : 'supported-seeded-only';
}

export function evidenceOf(
  proof: Proof,
  runs: readonly CaseRun[],
  judgements: Judgements,
): Evidence {
  const cases = runs.map((run) => caseEvidence(run, judgements, proof.fact));
  const counts = countsOf(cases);
  const reasons = reasonsOf(proof.fact, cases, counts);
  return {
    id: proof.id,
    comparedWith: comparedWith(proof),
    status: statusOf(proof.fact, cases, reasons),
    reasons,
    counts,
    missed: cases.filter((one) => one.caught === 'no').map((one) => one.name),
    cases,
  };
}

export function evidenceText(evidence: Evidence): string {
  return `${JSON.stringify(evidence, undefined, 2)}\n`;
}
