// Which call statements never return normally, so a branch that ends in one is an exit for every null
// rule alike (the SpotBugs null findings and NullBranchFallThrough both read this). Only calls that the
// source closes by construction count:
// A. a configured "<class>.<method>" (`java.neverReturns`), which wins over anything the code shows;
// B. a Play 1 `play.mvc.Controller` method that throws to end the request, called from a `static void`
//    method in a project that shows no Play 2 result type anywhere;
// C. a project method no subclass can replace and no overload can intercept: the call sits directly in
//    a named class body, names a method that class (or the class it is qualified by) declares exactly
//    once, `static`, `private` or `final` (or in a `final` class), with as many parameters as the call
//    has arguments and no same-named method in a project supertype, and whose body has no `return` and
//    ends in `throw` or another such call;
// D. a lambda local declared once in the method's outermost block, never reassigned or shadowed, whose
//    block body has no `return` and ends the same way.
// Anything else, overridable instance helpers included, needs a `java.neverReturns` entry.
import {
  closing,
  lineText,
  methodAt,
  offsetOfLine,
  type JavaClass,
  type JavaSource,
  type Member,
} from '../source-facts/java-model.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../shared/paths/glob.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';
import { classTable, type Lineage, type Located } from './class-lineage.mts';
import { playOneCalls } from './play-one.mts';
import { listLength, modifiersBefore, parameterCount, topLevel } from './type-text.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;
const escapeRegExp: (value: string) => string = escapeRegExpUntyped;

const FIXED = /\b(?:static|private|final)\b/u;
const FINAL = /\bfinal\b/u;
const CALL =
  /^(?:((?:[A-Za-z_$][\w$]*\s*\.\s*)*[A-Za-z_$][\w$]*)\s*\.\s*)?([A-Za-z_$][\w$]*)\s*\(/u;
const IF_KEYWORD = /\bif\s*\(/u;
const TYPE = String.raw`[A-Za-z_$][\w$.]*(?:\s*<[^;{}=]*>)?(?:\s*\[\s*\])*`;
const LAMBDA = String.raw`\s*(?:\([^()]*\)|[A-Za-z_$][\w$]*)\s*->\s*\{`;
const NOT_A_TYPE = new Set('return throw new case else yield assert instanceof'.split(' '));
// Methods of a functional interface value that do not run the lambda.
const NOT_INVOKING = new Set(
  'and andThen compose equals getClass hashCode negate or toString'.split(' '),
);

type At = { readonly file: string; readonly source: JavaSource; readonly at: number };

export type EndingCalls = {
  /** Whether a top-level statement of a branch whose text starts at `at` never returns. */
  readonly endsBranch: (place: At, text: string) => boolean;
  /** Whether the branch of the `if` on the line ends in a call that never returns. */
  readonly endsIfAt: (file: string, line: number) => boolean;
};

/** The branch an `if` or `else` runs from `from`: a block, or one statement. */
export function branchEnds(
  clean: string,
  from: number,
): { text: string; start: number; end: number } {
  const start = clean.slice(from).search(/\S/u) + from;
  if (clean[start] === '{') {
    const end = closing(clean, start);
    return { text: clean.slice(start + 1, end), start: start + 1, end };
  }
  const end = clean.indexOf(';', start);
  return { text: clean.slice(start, end), start, end };
}

/** `"a.b.C.m"` entries by their class, nested classes spelled with `.` or `$`: `a.b.C` -> `m`. */
function owners(configured: readonly string[]): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  for (const entry of configured) {
    const cut = entry.lastIndexOf('.');
    const owner = entry.slice(0, cut).replaceAll('$', '.');
    found.set(owner, new Set([...(found.get(owner) ?? []), entry.slice(cut + 1)]));
  }
  return found;
}

function declared(type: JavaClass, name: string): Member[] {
  return type.members.filter((member) => member.kind === 'method' && member.name === name);
}

export function endingCalls(index: SourceIndex, configured: readonly string[]): EndingCalls {
  const classes = classTable(index);
  const listed = owners(configured);
  const known = new Map<Member, boolean>();
  const playEnds = playOneCalls(index);

  function isListed(owner: string, name: string): boolean {
    return listed.get(owner)?.has(name) === true;
  }

  function listedIn(found: Lineage, name: string): boolean {
    return (
      found.classes.some((step) => isListed(step.name, name)) ||
      found.outside.some((owner) => isListed(owner, name))
    );
  }

  function memberEnds(where: Located, member: Member): boolean {
    const memo = known.get(member);
    if (memo !== undefined) {
      return memo;
    }
    known.set(member, false);
    const body = where.source.clean.slice(member.bodyStart + 1, member.end);
    const place = { file: where.file, source: where.source, at: member.bodyStart + 1 };
    const ends = !/\breturn\b/u.test(body) && lastEnds(place, body);
    known.set(member, ends);
    return ends;
  }

  function closedEnds(found: Located, name: string, count: number): boolean {
    const member = declared(found.type, name)[0];
    const lineage = classes.lineage(found);
    return (
      member !== undefined &&
      classes.declarations(found, name) === 1 &&
      (FIXED.test(member.header) ||
        FINAL.test(modifiersBefore(found.source.clean, found.type.start))) &&
      parameterCount(member.header) === count &&
      !lineage.ambiguous &&
      !classes.inherits(lineage, name) &&
      memberEnds(found, member)
    );
  }

  // An unqualified call reaches the innermost class with a member of that name; a name it does not
  // declare may still be a Play 1 controller method it inherits from outside the sources.
  function unqualifiedEnds(place: At, name: string, count: number): boolean {
    const callers = classes.at(place.file, place.source, place.at);
    if (callers.some((caller) => listedIn(classes.lineage(caller), name))) {
      return true;
    }
    const site = classes.member(place.file, place.source, place.at);
    if (site === undefined) {
      return false;
    }
    if (classes.declarations(site, name) > 0) {
      return closedEnds(site, name, count);
    }
    const lineage = classes.lineage(site);
    return (
      !lineage.ambiguous &&
      !classes.inherits(lineage, name) &&
      lineage.outside.some((owner) => playEnds(owner, name, place))
    );
  }

  // `super.name()` reaches a superclass method the calling class may not see the body of.
  function superEnds(place: At, name: string): boolean {
    const caller = classes.at(place.file, place.source, place.at)[0];
    const found = caller === undefined ? undefined : classes.lineage(caller);
    return found !== undefined && listedIn({ ...found, classes: found.classes.slice(1) }, name);
  }

  // `undefined` when the method declares no such local in its outermost block, so the name may be a
  // field or a class.
  function lambdaEnds(place: At, variable: string, name: string): boolean | undefined {
    const method = methodAt(place.source, place.at);
    if (method === undefined) {
      return undefined;
    }
    const { clean } = place.source;
    const id = escapeRegExp(variable);
    const outermost = topLevel(clean.slice(method.bodyStart + 1, place.at));
    const declaration = new RegExp(
      `(?:^|[;{}])\\s*(?:final\\s+)?${TYPE}\\s+${id}\\s*=${LAMBDA}`,
      'u',
    );
    const found = declaration.exec(outermost);
    if (found === null) {
      return undefined;
    }
    const whole = clean.slice(method.start, method.end);
    const assigned = [...whole.matchAll(new RegExp(`(?<![\\w$.])${id}\\s*=(?!=)`, 'gu'))].length;
    const typed = [
      ...whole.matchAll(
        new RegExp(`(?:(?<![\\w$])([\\w$]+)|(?<!-)[>\\]])\\s+${id}(?![\\w$])`, 'gu'),
      ),
    ];
    const parameter = new RegExp(`(?<![\\w$.])${id}\\s*(?:->|[,)][^;{}()]*\\)?\\s*->)`, 'u');
    const declarations = typed.filter((match) => !NOT_A_TYPE.has(match[1] ?? '')).length;
    const start = method.bodyStart + 1 + found.index + found[0].length - 1;
    const body = clean.slice(start + 1, closing(clean, start));
    return (
      !NOT_INVOKING.has(name) &&
      assigned === 1 &&
      declarations === 1 &&
      !parameter.test(whole) &&
      !/\breturn\b/u.test(body) &&
      lastEnds({ ...place, at: start + 1 }, body)
    );
  }

  function qualifiedEnds(place: At, receiver: string, name: string, count: number): boolean {
    const site = classes.member(place.file, place.source, place.at);
    const lambda =
      site === undefined || receiver.includes('.') ? undefined : lambdaEnds(place, receiver, name);
    if (lambda !== undefined) {
      return lambda;
    }
    const from = classes.at(place.file, place.source, place.at)[0];
    const target =
      from === undefined ? { ambiguous: true as const } : classes.resolve(from, receiver);
    if ('found' in target) {
      return (
        listedIn(classes.lineage(target.found), name) ||
        (site !== undefined && closedEnds(target.found, name, count))
      );
    }
    return (
      'outside' in target &&
      target.outside.some((owner) => isListed(owner, name) || playEnds(owner, name, place))
    );
  }

  function callEnds(place: At, statement: string): boolean {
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
      return superEnds(place, name);
    }
    return receiver === undefined || receiver === 'this'
      ? unqualifiedEnds(place, name, count)
      : qualifiedEnds(place, receiver, name, count);
  }

  function statements(text: string, separators: RegExp): string[] {
    return topLevel(text)
      .split(separators)
      .map((statement) => statement.trim())
      .filter(Boolean);
  }

  function lastEnds(place: At, body: string): boolean {
    const last = statements(body, /[;}]/u).at(-1) ?? '';
    return /^throw\b/u.test(last) || callEnds(place, last);
  }

  function endsBranch(place: At, text: string): boolean {
    return statements(text, /[;{}]/u).some((statement) => callEnds(place, statement));
  }

  function endsIfAt(file: string, line: number): boolean {
    const source = index.source(file);
    const keyword = source === undefined ? null : IF_KEYWORD.exec(lineText(source.clean, line));
    if (source === undefined || keyword === null) {
      return false;
    }
    const open = offsetOfLine(source.clean, line) + keyword.index + keyword[0].length - 1;
    const branch = branchEnds(source.clean, balancedEnd(source.clean, open, PARENTHESES) + 1);
    return endsBranch({ file, source, at: branch.start }, branch.text);
  }

  return { endsBranch, endsIfAt };
}
