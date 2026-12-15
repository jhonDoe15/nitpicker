// Which call statements never return normally: a project method whose body always ends in `throw` or in
// another such call, a configured "<class>.<method>" (`java.neverReturns`), or a Play 1.x controller method,
// which ends the request by throwing. The null findings of SpotBugs and NullBranchFallThrough both read this,
// so a branch that ends in such a call is an exit for every null rule alike.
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
  depthChange as depthChangeUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../shared/paths/glob.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';
import { classTable, type Lineage, type Located } from './class-lineage.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;
const depthChange: (character: string, left: string, right: string) => number = depthChangeUntyped;
const escapeRegExp: (value: string) => string = escapeRegExpUntyped;

const PLAY_OWNER = 'play.mvc.Controller';
const PLAY_ENDING_CALLS = new Set([
  'badRequest',
  'error',
  'forbidden',
  'notFound',
  'notModified',
  'ok',
  'redirect',
  'redirectToStatic',
  'render',
  'renderBinary',
  'renderHtml',
  'renderJSON',
  'renderJson',
  'renderTemplate',
  'renderText',
  'renderXml',
  'todo',
  'unauthorized',
]);
// Play 2 also has a `play.mvc.Controller`, but its `ok()` and `notFound()` return a `Result`, often
// inside a `CompletionStage<Result>`. Play 1 calls them from `static void` actions and helpers.
const PLAY_2 = /\bplay\s*\.\s*mvc\s*\.\s*Results?\b|\bResult\s*(?:>|[A-Za-z_$][\w$]*\s*\()/u;
const STATIC = /\bstatic\b/u;
const VOID_METHOD = /\bvoid\s+[A-Za-z_$][\w$]*\s*\(/u;
const CALL =
  /^(?:((?:[A-Za-z_$][\w$]*\s*\.\s*)*[A-Za-z_$][\w$]*)\s*\.\s*)?([A-Za-z_$][\w$]*)\s*\(/u;
const IF_KEYWORD = /\bif\s*\(/u;

type Caller = { readonly callers: readonly Located[]; readonly place: At };
type At = { readonly file: string; readonly source: JavaSource; readonly at: number };

export type EndingCalls = {
  /** Whether a top-level statement of a branch whose text starts at `at` never returns. */
  readonly endsBranch: (place: At, text: string) => boolean;
  /** Whether the branch of the `if` on the line ends in a call that never returns. */
  readonly endsIfAt: (file: string, line: number) => boolean;
};

/** The text with nested blocks blanked, so only the statements of the block itself are left. */
export function topLevel(text: string): string {
  let depth = 0;
  return text
    .split('')
    .map((character) => {
      const shown = depth === 0 || character === '{' || character === '}' ? character : ' ';
      depth += depthChange(character, '{', '}');
      return shown;
    })
    .join('');
}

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

  /** Positive Play 1 evidence: the call sits in a `static void` method, and no class it runs in uses
   * Play 2's `Result`. */
  function playOne({ callers, place }: Caller): boolean {
    const method = methodAt(place.source, place.at);
    return (
      method !== undefined &&
      STATIC.test(method.header) &&
      VOID_METHOD.test(method.header) &&
      !callers.some(({ source }) => PLAY_2.test(source.clean))
    );
  }

  function listedEnds(owner: string, name: string, caller: Caller): boolean {
    const play = owner === PLAY_OWNER && PLAY_ENDING_CALLS.has(name) && playOne(caller);
    return play || listed.get(owner)?.has(name) === true;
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

  /** Whether a method can be overridden, so a call to it may run a subclass's version. */
  function overridable(step: Located, member: Member): boolean {
    const modifiers = /\b(?:static|private|final)\b/u;
    const header = step.source.clean.slice(step.type.start, step.type.open);
    return !modifiers.test(member.header) && !/\bfinal\b/u.test(header);
  }

  /** Whether every project subclass's own version of the method ends too (a subclass whose superclass
   * cannot be told apart counts as one). */
  function overridesEnd(step: Located, name: string): boolean {
    return classes
      .all()
      .filter((other) => {
        const { classes: chain, ambiguous } = classes.lineage(other);
        return (
          other.type !== step.type && (ambiguous || chain.some(({ type }) => type === step.type))
        );
      })
      .every(
        (other) =>
          listed.get(other.name)?.has(name) === true ||
          declared(other.type, name).every((member) => memberEnds(other, member)),
      );
  }

  /** Whether the call reaches a method that never returns, walking the lineage from its first class;
   * a configured entry for a class on the way wins over what its body shows. A `virtual` call also
   * needs every subclass override to end. */
  function lineageEnds(
    found: Lineage,
    name: string,
    { callers, place, virtual }: Caller & { virtual: boolean },
  ): boolean | undefined {
    for (const step of found.classes) {
      if (listed.get(step.name)?.has(name) === true) {
        return true;
      }
      const methods = declared(step.type, name);
      if (methods.length > 0) {
        const dispatched = virtual && methods.some((member) => overridable(step, member));
        return (
          methods.every((member) => memberEnds(step, member)) &&
          (!dispatched || overridesEnd(step, name))
        );
      }
    }
    if (found.ambiguous) {
      return false;
    }
    return found.outside.some((owner) => listedEnds(owner, name, { callers, place })) || undefined;
  }

  // `super.name()` starts at the superclass of the calling class and does not dispatch.
  function unqualifiedEnds(place: At, name: string, fromSuper: boolean): boolean {
    for (const caller of classes.at(place.file, place.source, place.at)) {
      const found = classes.lineage(caller);
      const searched = fromSuper ? { ...found, classes: found.classes.slice(1) } : found;
      const ends = lineageEnds(searched, name, {
        callers: found.classes,
        place,
        virtual: !fromSuper,
      });
      if (ends !== undefined || fromSuper) {
        return ends === true;
      }
    }
    return false;
  }

  // A local that holds a lambda ends the branch only when it is assigned once, so it holds that lambda
  // on every path, and the lambda's body has no `return` and ends in `throw` or a never-returning call.
  function lambdaEnds(place: At, variable: string): boolean | undefined {
    const method = methodAt(place.source, place.at);
    if (method === undefined) {
      return undefined;
    }
    const { clean } = place.source;
    const name = `(?<![\\w$.])${escapeRegExp(variable)}\\s*=`;
    const lambda = `\\s*(?:\\([^()]*\\)|[A-Za-z_$][\\w$]*)\\s*->\\s*`;
    const before = clean.slice(method.bodyStart, place.at);
    const last = [...before.matchAll(new RegExp(name + lambda, 'gu'))].at(-1);
    if (last === undefined) {
      return undefined;
    }
    const body = clean.slice(method.bodyStart, method.end);
    if ([...body.matchAll(new RegExp(`${name}(?!=)`, 'gu'))].length !== 1) {
      return false;
    }
    const start = method.bodyStart + last.index + last[0].length;
    if (clean[start] !== '{') {
      return callEnds(
        { ...place, at: start },
        clean.slice(start, clean.indexOf(';', start)).trim(),
      );
    }
    const text = clean.slice(start + 1, closing(clean, start));
    return !/\breturn\b/u.test(text) && lastEnds({ ...place, at: start + 1 }, text);
  }

  function qualifiedEnds(place: At, receiver: string, name: string): boolean {
    const lambda = receiver.includes('.') ? undefined : lambdaEnds(place, receiver);
    if (lambda !== undefined) {
      return lambda;
    }
    const callers = classes.at(place.file, place.source, place.at);
    const from = callers[0];
    const target =
      from === undefined ? { ambiguous: true as const } : classes.resolve(from, receiver);
    if ('found' in target) {
      return (
        lineageEnds(classes.lineage(target.found), name, { callers, place, virtual: false }) ===
        true
      );
    }
    return (
      'outside' in target &&
      target.outside.some((owner) => listedEnds(owner, name, { callers, place }))
    );
  }

  function callEnds(place: At, statement: string): boolean {
    const call = CALL.exec(statement);
    const name = call?.[2];
    if (call === null || name === undefined) {
      return false;
    }
    if (balancedEnd(statement, call[0].length - 1, PARENTHESES) !== statement.length - 1) {
      return false;
    }
    const receiver = call[1]?.replaceAll(/\s/gu, '');
    return receiver === undefined || receiver === 'this' || receiver === 'super'
      ? unqualifiedEnds(place, name, receiver === 'super')
      : qualifiedEnds(place, receiver, name);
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
