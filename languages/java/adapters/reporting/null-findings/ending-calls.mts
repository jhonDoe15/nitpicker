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
} from '../source-facts/java-model.mts';
import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../shared/paths/glob.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';
import { classTable, type Lineage, type Located } from './class-lineage.mts';
import { runsLambda } from './jdk-functions.mts';
import { knownMembers, OBJECT_METHODS, playOneCalls } from './play-one.mts';
import {
  branchEnds,
  guardAt,
  listLength,
  owners,
  modifiersBefore,
  parameterCount,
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
const NOT_A_TYPE = new Set('return throw new case else yield assert instanceof'.split(' '));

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

export function endingCalls(index: SourceIndex, configured: readonly string[]): EndingCalls {
  const classes = classTable(index);
  const listed = owners(configured);
  const known = new Map<Member, boolean>();
  const playEnds = playOneCalls(index);

  function isListed(owner: string, name: string): boolean {
    return listed.get(owner)?.has(name) === true;
  }

  // Where a call to `name` binds in a lineage, for `java.neverReturns`: `true` at a configured method,
  // `false` at an unconfigured declaration or a superclass it cannot read, `undefined` when no class
  // there has the name, so an unqualified call goes on to the enclosing class.
  function boundListed(found: Lineage, name: string): boolean | undefined {
    for (const step of found.classes) {
      if (isListed(step.name, name) || classes.declarations(step, name) > 0) {
        return isListed(step.name, name);
      }
    }
    if (found.outside.some((owner) => isListed(owner, name))) {
      return true;
    }
    return found.ambiguous || found.outside.length > 0 ? false : undefined;
  }

  // A superclass outside the sources may declare an overload javac picks instead, unless its methods
  // are known; `Object`'s methods are inherited by every class.
  function outsideOverloads(found: Lineage, name: string): boolean {
    const known = found.outside.map(knownMembers).find((members) => members !== undefined);
    return (
      OBJECT_METHODS.has(name) ||
      (found.outside.length > 0 && (known === undefined || known.has(name)))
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
      (FIXED.test(member.header.slice(0, member.header.indexOf('('))) ||
        FINAL.test(modifiersBefore(found.source.clean, found.type.start))) &&
      parameterCount(member.header) === count &&
      !lineage.ambiguous &&
      !classes.inherits(lineage, name) &&
      !outsideOverloads(lineage, name) &&
      memberEnds(found, member)
    );
  }

  // An unqualified call reaches the innermost class with a member of that name; a name it does not
  // declare may still be a Play 1 controller method it inherits from outside the sources.
  function unqualifiedEnds(place: At, name: string, count: number): boolean {
    for (const caller of classes.at(place.file, place.source, place.at)) {
      const bound = boundListed(classes.lineage(caller), name);
      if (bound !== undefined) {
        if (bound) {
          return true;
        }
        break;
      }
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
    return (
      found !== undefined &&
      boundListed({ ...found, classes: found.classes.slice(1) }, name) === true
    );
  }

  // `undefined` when the method declares no such local in its outermost block, so the name may be a
  // field or a class.
  function lambdaEnds(
    place: At,
    site: Located,
    variable: string,
    name: string,
  ): boolean | undefined {
    const method = methodAt(place.source, place.at);
    if (method === undefined) {
      return undefined;
    }
    const { clean } = place.source;
    const id = escapeRegExp(variable);
    const outermost = topLevel(clean.slice(method.bodyStart + 1, place.at));
    const declaration = new RegExp(
      `(?:^|[;{}])\\s*(?:final\\s+)?(${TYPE})\\s+${id}\\s*=${LAMBDA}`,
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
      runsLambda(String(found[1]), name, (written) => classes.resolve(site, written)) &&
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
      site === undefined || receiver.includes('.')
        ? undefined
        : lambdaEnds(place, site, receiver, name);
    if (lambda !== undefined) {
      return lambda;
    }
    const from = classes.at(place.file, place.source, place.at)[0];
    const target =
      from === undefined ? { ambiguous: true as const } : classes.resolve(from, receiver);
    if ('found' in target) {
      return (
        boundListed(classes.lineage(target.found), name) === true ||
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

  function endsIfAt(file: string, line: number, checked?: string): boolean {
    const source = index.source(file);
    if (source === undefined) {
      return false;
    }
    const open = guardAt(source.clean, line, checked);
    if (open === undefined) {
      return false;
    }
    const { clean } = source;
    const branch = branchEnds(clean, balancedEnd(clean, open, PARENTHESES) + 1);
    return endsBranch({ file, source, at: branch.start }, branch.text);
  }

  return { endsBranch, endsIfAt };
}
