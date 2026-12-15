// Which call statements never return normally, so a branch that ends in one is an exit for every null
// rule alike (the SpotBugs null findings and NullBranchFallThrough both read this). Only calls that the
// source closes by construction count:
// A. a configured "<class>.<method>" (`java.neverReturns`) the call binds to, which wins over anything
//    the code shows;
// B. a Play 1 `play.mvc.Controller` method that throws to end the request, called from a `static void`
//    method in a project that shows no Play 2 result type anywhere;
// C. a project method no subclass can replace and no overload can intercept: the call sits directly in
//    a named class body, names a method that class (or the class it is qualified by) declares exactly
//    once, `static`, `private` or `final` (or in a `final` class), with as many parameters as the call
//    has arguments and no same-named method in a supertype (a library one counts as having it, unless
//    its methods are known), and whose body has no `return` and ends in `throw` or another such call;
// D. the functional method of a JDK-typed lambda local declared once in the method's outermost block,
//    never reassigned or shadowed, whose block body has no `return` and ends the same way.
// Anything else, overridable instance helpers included, needs a `java.neverReturns` entry.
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

/** What one `endingCalls` table reads: the class facts, the configured owners and the members already
 * judged. */
type Facts = {
  readonly index: SourceIndex;
  readonly classes: ClassTable;
  readonly listed: ReadonlyMap<string, ReadonlySet<string>>;
  readonly known: Map<Member, boolean>;
  readonly playEnds: (owner: string, name: string, place: At) => boolean;
};
type Call = { readonly name: string; readonly count: number };

function isListed(facts: Facts, owner: string, name: string): boolean {
  return facts.listed.get(owner)?.has(name) === true;
}

// Where a call to `name` binds in a lineage, for `java.neverReturns`: `true` at a configured method,
// `false` at an unconfigured member (declared, or inherited from an interface) or a supertype it
// cannot read, `undefined` when no class there has the name, so an unqualified call goes on to the
// enclosing class.
function boundListed(facts: Facts, found: Lineage, name: string): boolean | undefined {
  const { classes } = facts;
  const bound = found.classes.find(
    (step) =>
      isListed(facts, step.name, name) ||
      classes.declarations(step, name) > 0 ||
      classes.interfacesHave(step, name),
  );
  if (bound !== undefined) {
    return isListed(facts, bound.name, name);
  }
  if (found.outside.some((owner) => isListed(facts, owner, name))) {
    return true;
  }
  return found.ambiguous || found.outside.length > 0 ? false : undefined;
}

function memberEnds(facts: Facts, where: Located, member: Member): boolean {
  const memo = facts.known.get(member);
  if (memo !== undefined) {
    return memo;
  }
  facts.known.set(member, false);
  const body = where.source.clean.slice(member.bodyStart + 1, member.end);
  const place = { file: where.file, source: where.source, at: member.bodyStart + 1 };
  const ends = !/\breturn\b/u.test(body) && lastEnds(facts, place, body);
  facts.known.set(member, ends);
  return ends;
}

function closedEnds(facts: Facts, found: Located, { name, count }: Call): boolean {
  const { classes } = facts;
  const member = declared(found.type, name)[0];
  const lineage = classes.lineage(found);
  return (
    member !== undefined &&
    classes.declarations(found, name) === 1 &&
    (FIXED.test(member.header.slice(0, member.header.indexOf('('))) ||
      FINAL.test(statementPrefix(found.source.clean, found.type.start))) &&
    parameterCount(member.header) === count &&
    !lineage.ambiguous &&
    !classes.inherits(lineage, name) &&
    !outsideOverloads(lineage.outside, name) &&
    memberEnds(facts, found, member)
  );
}

/** How the nearest enclosing class that has the name binds a configured entry (see boundListed). */
function enclosingBound(facts: Facts, place: At, name: string): boolean | undefined {
  for (const caller of facts.classes.at(place.file, place.source, place.at)) {
    const bound = boundListed(facts, facts.classes.lineage(caller), name);
    if (bound !== undefined) {
      return bound;
    }
  }
  return undefined;
}

// An unqualified call reaches the innermost class with a member of that name; a name it does not
// declare may still be a Play 1 controller method it inherits from outside the sources.
// A call in a body the class table does not model (anonymous class, enum, interface) may bind to a
// member of that body, so neither a configured entry nor a project method applies there.
function unqualifiedEnds(facts: Facts, place: At, call: Call): boolean {
  const { classes } = facts;
  const site = classes.member(place.file, place.source, place.at);
  if (site === undefined) {
    return false;
  }
  if (enclosingBound(facts, place, call.name) === true) {
    return true;
  }
  if (classes.declarations(site, call.name) > 0) {
    return closedEnds(facts, site, call);
  }
  const lineage = classes.lineage(site);
  return (
    !lineage.ambiguous &&
    !classes.inherits(lineage, call.name) &&
    lineage.outside.some((owner) => facts.playEnds(owner, call.name, place))
  );
}

// `super.name()` reaches a superclass method the calling class may not see the body of.
function superEnds(facts: Facts, place: At, name: string): boolean {
  const caller = facts.classes.member(place.file, place.source, place.at);
  const found = caller === undefined ? undefined : facts.classes.lineage(caller);
  return (
    found !== undefined &&
    boundListed(facts, { ...found, classes: found.classes.slice(1) }, name) === true
  );
}

// `undefined` when the method declares no such local in its outermost block, so the name may be a
// field or a class.
function lambdaEnds(
  facts: Facts,
  place: At,
  use: { readonly site: Located; readonly variable: string; readonly name: string },
): boolean | undefined {
  const method = methodAt(place.source, place.at);
  const { clean } = place.source;
  const id = escapeRegExp(use.variable);
  const declaration = new RegExp(
    `(?:^|[;{}])\\s*(?:final\\s+)?(${TYPE})\\s+${id}\\s*=${LAMBDA}`,
    'u',
  );
  const found =
    method === undefined
      ? null
      : declaration.exec(topLevel(clean.slice(method.bodyStart + 1, place.at)));
  if (method === undefined || found === null) {
    return undefined;
  }
  const start = method.bodyStart + 1 + found.index + found[0].length - 1;
  const body = clean.slice(start + 1, closing(clean, start));
  return (
    runsLambda(String(found[1]), use.name, (written) => facts.classes.resolve(use.site, written)) &&
    soleLocal(clean.slice(method.start, method.end), id) &&
    !/\breturn\b/u.test(body) &&
    lastEnds(facts, { ...place, at: start + 1 }, body)
  );
}

function qualifiedEnds(
  facts: Facts,
  place: At,
  call: Call & { readonly receiver: string },
): boolean {
  const { classes } = facts;
  const { receiver, name } = call;
  const site = classes.member(place.file, place.source, place.at);
  const lambda =
    site === undefined || receiver.includes('.')
      ? undefined
      : lambdaEnds(facts, place, { site, variable: receiver, name });
  if (lambda !== undefined) {
    return lambda;
  }
  const from = classes.at(place.file, place.source, place.at)[0];
  const target =
    from === undefined ? { ambiguous: true as const } : classes.resolve(from, receiver);
  if ('found' in target) {
    return (
      boundListed(facts, classes.lineage(target.found), name) === true ||
      (site !== undefined && closedEnds(facts, target.found, call))
    );
  }
  return (
    'outside' in target &&
    target.outside.some(
      (owner) => isListed(facts, owner, name) || facts.playEnds(owner, name, place),
    )
  );
}

function callEnds(facts: Facts, place: At, statement: string): boolean {
  const call = CALL.exec(statement);
  const name = call?.[2];
  if (call === null || name === undefined) {
    return false;
  }
  const close = balancedEnd(statement, call[0].length - 1, PARENTHESES);
  if (close !== statement.length - 1) {
    return false;
  }
  const count = listLength(statement.slice(call[0].length, close), '([{', ')]}');
  const receiver = call[1]?.replaceAll(/\s/gu, '');
  if (receiver === 'super') {
    return superEnds(facts, place, name);
  }
  return receiver === undefined || receiver === 'this'
    ? unqualifiedEnds(facts, place, { name, count })
    : qualifiedEnds(facts, place, { receiver, name, count });
}

function lastEnds(facts: Facts, place: At, body: string): boolean {
  const last = statements(body, /[;}]/u).at(-1) ?? '';
  return /^throw\b/u.test(last) || callEnds(facts, place, last);
}

function endsBranch(facts: Facts, place: At, text: string): boolean {
  return statements(text, /[;{}]/u).some((statement) => callEnds(facts, place, statement));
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
