import {
  closing,
  methodAt,
  type JavaClass,
  type JavaSource,
  type Member,
} from '../../source-facts/java-model.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../../shared/source-text/brackets/balanced.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../../shared/paths/glob.mts';
import type { SourceIndex } from '../../source-facts/source-index.mts';
import { classTable, type ClassTable, type Lineage, type Located } from './class-lineage.mts';
import { statementPrefix } from '../../../../fix/recipes/shared/spans.mts';
import { ABSENT, LISTED, NOT_A_LOCAL, RETURNS } from './results/step-names.mts';
import { runsLambda, soleLocal } from './jdk-functions.mts';
import { outsideOverloads, playOneCalls } from './play-one.mts';
import {
  branchEnds,
  guardAt,
  listLength,
  owners,
  parameterCount,
  statements,
  topLevel,
} from './type-text.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;
const escapeRegExp: (value: string) => string = escapeRegExpUntyped;

const FIXED = /\b(?:static|private|final)\b/u;
const FINAL = /\bfinal\b/u;
const CALL =
  /^(?:((?:[A-Za-z_$][\w$]*\s*\.\s*)*[A-Za-z_$][\w$]*)\s*\.\s*)?([A-Za-z_$][\w$]*)\s*\(/u;
const TYPE = String.raw`[A-Za-z_$][\w$.]*(?:\s*<[^;{}=]*>)?(?:\s*\[\s*\])*`;
const LAMBDA = String.raw`\s*(?:\([^()]*\)|[A-Za-z_$][\w$]*)\s*->\s*\{`;

type At = { readonly file: string; readonly source: JavaSource; readonly at: number };

export type EndingCalls = {
  /** Whether a top-level statement of a branch whose text starts at `at` never returns. */
  readonly endsBranch: (place: At, text: string) => boolean;
  /** Whether the branch of the `if` on the line ends in a call that never returns. With more than one
   * `if` on the line, `checked` names the value whose null check the finding is about. */
  readonly endsIfAt: (file: string, line: number, checked?: string) => boolean;
};

function declared(type: JavaClass, name: string): Member[] {
  return type.members.filter((member) => member.kind === 'method' && member.name === name);
}

type Facts = {
  readonly index: SourceIndex;
  readonly classes: ClassTable;
  readonly listed: ReadonlyMap<string, ReadonlySet<string>>;
  readonly known: Map<Member, boolean>;
  readonly playEnds: (owner: string, name: string, place: At) => boolean;
};
type Call = { readonly name: string; readonly count: number };

type Binding = 'listed' | 'unlisted' | 'absent';
type Step = 'ends' | 'returns' | Next;
type Next = { readonly place: At; readonly body: string; readonly member?: Member };

function verdict(ends: boolean): Step {
  return ends ? 'ends' : RETURNS;
}

function bodyStep(place: At, body: string, member?: Member): Step {
  if (/\breturn\b/u.test(body)) {
    return RETURNS;
  }
  return member === undefined ? { place, body } : { place, body, member };
}

function isListed(facts: Facts, owner: string, name: string): boolean {
  return facts.listed.get(owner)?.has(name) === true;
}

function boundListed(facts: Facts, found: Lineage, name: string): Binding {
  const { classes } = facts;
  const bound = found.classes.find(
    (step) =>
      isListed(facts, step.name, name) ||
      classes.declarations(step, name) > 0 ||
      classes.interfacesHave(step, name),
  );
  if (bound !== undefined) {
    return isListed(facts, bound.name, name) ? LISTED : 'unlisted';
  }
  if (found.outside.some((owner) => isListed(facts, owner, name))) {
    return LISTED;
  }
  return found.ambiguous || found.outside.length > 0 ? 'unlisted' : ABSENT;
}

function closedStep(facts: Facts, found: Located, { name, count }: Call): Step {
  const { classes } = facts;
  const member = declared(found.type, name)[0];
  const lineage = classes.lineage(found);
  const closed =
    member !== undefined &&
    classes.declarations(found, name) === 1 &&
    (FIXED.test(member.header.slice(0, member.header.indexOf('('))) ||
      FINAL.test(statementPrefix(found.source.clean, found.type.start))) &&
    parameterCount(member.header) === count &&
    !lineage.ambiguous &&
    !classes.inherits(lineage, name) &&
    !outsideOverloads(lineage.outside, name);
  if (!closed) {
    return RETURNS;
  }
  const memo = facts.known.get(member);
  const place = { file: found.file, source: found.source, at: member.bodyStart + 1 };
  return memo === undefined
    ? bodyStep(place, found.source.clean.slice(member.bodyStart + 1, member.end), member)
    : verdict(memo);
}

function enclosingBound(facts: Facts, place: At, name: string): Binding {
  const bindings = facts.classes
    .at(place.file, place.source, place.at)
    .map((caller) => boundListed(facts, facts.classes.lineage(caller), name));
  return bindings.find((binding) => binding !== ABSENT) ?? ABSENT;
}

function unqualifiedStep(facts: Facts, place: At, call: Call): Step {
  const { classes } = facts;
  const site = classes.member(place.file, place.source, place.at);
  if (site === undefined) {
    return RETURNS;
  }
  if (enclosingBound(facts, place, call.name) === LISTED) {
    return 'ends';
  }
  if (classes.declarations(site, call.name) > 0) {
    return closedStep(facts, site, call);
  }
  const lineage = classes.lineage(site);
  return verdict(
    !lineage.ambiguous &&
      !classes.inherits(lineage, call.name) &&
      lineage.outside.some((owner) => facts.playEnds(owner, call.name, place)),
  );
}

function superStep(facts: Facts, place: At, name: string): Step {
  const caller = facts.classes.member(place.file, place.source, place.at);
  const found = caller === undefined ? undefined : facts.classes.lineage(caller);
  return verdict(
    found !== undefined &&
      boundListed(facts, { ...found, classes: found.classes.slice(1) }, name) === LISTED,
  );
}

function lambdaStep(
  facts: Facts,
  place: At,
  use: { readonly site: Located; readonly variable: string; readonly name: string },
): Step | 'not-a-local' {
  const method = methodAt(place.source, place.at);
  const { clean } = place.source;
  const id = escapeRegExp(use.variable);
  const declaration = new RegExp(
    `(?:^|[;{}])\\s*(?:final\\s+)?(${TYPE})\\s+${id}\\s*=${LAMBDA}`,
    'u',
  );
  const found =
    method === undefined
      ? undefined
      : (declaration.exec(topLevel(clean.slice(method.bodyStart + 1, place.at))) ?? undefined);
  if (method === undefined || found === undefined) {
    return NOT_A_LOCAL;
  }
  const start = method.bodyStart + 1 + found.index + found[0].length - 1;
  const lambda =
    runsLambda(String(found[1]), use.name, (written) => facts.classes.resolve(use.site, written)) &&
    soleLocal(clean.slice(method.start, method.end), id);
  return lambda
    ? bodyStep({ ...place, at: start + 1 }, clean.slice(start + 1, closing(clean, start)))
    : RETURNS;
}

function qualifiedStep(facts: Facts, place: At, call: Call & { readonly receiver: string }): Step {
  const { classes } = facts;
  const { receiver, name } = call;
  const site = classes.member(place.file, place.source, place.at);
  const lambda =
    site === undefined || receiver.includes('.')
      ? NOT_A_LOCAL
      : lambdaStep(facts, place, { site, variable: receiver, name });
  if (lambda !== NOT_A_LOCAL) {
    return lambda;
  }
  const from = classes.at(place.file, place.source, place.at)[0];
  const target =
    from === undefined ? { ambiguous: true as const } : classes.resolve(from, receiver);
  if ('found' in target) {
    if (boundListed(facts, classes.lineage(target.found), name) === LISTED) {
      return 'ends';
    }
    return site === undefined ? RETURNS : closedStep(facts, target.found, call);
  }
  return verdict(
    'outside' in target &&
      target.outside.some(
        (owner) => isListed(facts, owner, name) || facts.playEnds(owner, name, place),
      ),
  );
}

function callStep(facts: Facts, place: At, statement: string): Step {
  const call = CALL.exec(statement) ?? undefined;
  const name = call?.[2];
  if (call === undefined || name === undefined) {
    return RETURNS;
  }
  const close = balancedEnd(statement, call[0].length - 1, PARENTHESES);
  if (close !== statement.length - 1) {
    return RETURNS;
  }
  const count = listLength(statement.slice(call[0].length, close), '([{', ')]}');
  const receiver = call[1]?.replaceAll(/\s/gu, '');
  if (receiver === 'super') {
    return superStep(facts, place, name);
  }
  return receiver === undefined || receiver === 'this'
    ? unqualifiedStep(facts, place, { name, count })
    : qualifiedStep(facts, place, { receiver, name, count });
}

function lastStep(facts: Facts, { place, body }: Next): Step {
  const last = statements(body, /[;}]/u).at(-1) ?? '';
  return /^throw\b/u.test(last) ? 'ends' : callStep(facts, place, last);
}

function chainEnds(facts: Facts, first: Step): boolean {
  const chain = typeof first === 'object' ? [first] : [];
  let last: 'ends' | 'returns' = typeof first === 'object' ? RETURNS : first;
  for (const next of chain) {
    if (next.member !== undefined) {
      facts.known.set(next.member, false);
    }
    const step = lastStep(facts, next);
    if (typeof step === 'object') {
      chain.push(step);
    } else {
      last = step;
    }
  }
  const ends = last === 'ends';
  for (const { member } of chain) {
    if (member !== undefined) {
      facts.known.set(member, ends);
    }
  }
  return ends;
}

function endsBranch(facts: Facts, place: At, text: string): boolean {
  return statements(text, /[;{}]/u).some((statement) =>
    chainEnds(facts, callStep(facts, place, statement)),
  );
}

function endsIfAt(
  facts: Facts,
  file: string,
  { line, checked }: { readonly line: number; readonly checked: string | undefined },
): boolean {
  const source = facts.index.source(file);
  const open = source === undefined ? undefined : guardAt(source.clean, line, checked);
  if (source === undefined || open === undefined) {
    return false;
  }
  const { clean } = source;
  const branch = branchEnds(clean, balancedEnd(clean, open, PARENTHESES) + 1);
  return endsBranch(facts, { file, source, at: branch.start }, branch.text);
}

/** Which call statements never return, for every null rule alike. Only calls the source closes by
 * construction count: a `java.neverReturns` entry where the call binds, a Play 1 controller method, a
 * project method nothing can stand in for, or a JDK-typed lambda local; anything the text cannot settle
 * keeps the finding. docs/java-preset/null-branches-that-fall-through.md lists the exact conditions. */
export function endingCalls(index: SourceIndex, configured: readonly string[]): EndingCalls {
  const facts: Facts = {
    index,
    classes: classTable(index),
    listed: owners(configured),
    known: new Map(),
    playEnds: playOneCalls(index),
  };
  return {
    endsBranch: (place, text) => endsBranch(facts, place, text),
    endsIfAt: (file, line, checked) => endsIfAt(facts, file, { line, checked }),
  };
}
