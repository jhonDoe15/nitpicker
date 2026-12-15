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
// Play 2 also has a `play.mvc.Controller`, but its `ok()` and `notFound()` return a `Result`.
const PLAY_2 = /\bplay\s*\.\s*mvc\s*\.\s*Results?\b|\bResult\s+[A-Za-z_$][\w$]*\s*\(/u;
const CALL =
  /^(?:((?:[A-Za-z_$][\w$]*\s*\.\s*)*[A-Za-z_$][\w$]*)\s*\.\s*)?([A-Za-z_$][\w$]*)\s*\(/u;
const EXTENDS = /\bextends\s+([\w$.]+)/u;
const IMPORT = /^\s*import\s+([\w$.]+?)(\.\*)?\s*;/gmu;
const PACKAGE = /^\s*package\s+([\w$.]+)\s*;/mu;
const IF_KEYWORD = /\bif\s*\(/u;
const OWN_RECEIVERS = new Set(['this', 'super']);

type Located = { readonly file: string; readonly source: JavaSource; readonly type: JavaClass };
type Lineage = { readonly classes: readonly Located[]; readonly outside: readonly string[] };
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

/** `"a.b.C.m"` entries by their class: `a.b.C` -> `m`. */
function owners(configured: readonly string[]): Map<string, Set<string>> {
  const found = new Map<string, Set<string>>();
  for (const entry of configured) {
    const cut = entry.lastIndexOf('.');
    const owner = entry.slice(0, cut);
    found.set(owner, new Set([...(found.get(owner) ?? []), entry.slice(cut + 1)]));
  }
  return found;
}

/** The full names a class name written in a file can stand for, from its imports and package. */
function qualified(source: JavaSource, written: string): string[] {
  if (written.includes('.')) {
    return [written];
  }
  const imports = [...source.clean.matchAll(IMPORT)];
  const exact = imports.find((match) => !match[2] && match[1]?.split('.').at(-1) === written);
  if (exact?.[1] !== undefined) {
    return [exact[1]];
  }
  const local = PACKAGE.exec(source.clean)?.[1];
  return [
    ...imports.filter((match) => match[2]).map((match) => `${String(match[1])}.${written}`),
    local === undefined ? written : `${local}.${written}`,
  ];
}

function declared(type: JavaClass, name: string): Member[] {
  return type.members.filter((member) => member.kind === 'method' && member.name === name);
}

function classIndex(index: SourceIndex): Map<string, Located[]> {
  const byName = new Map<string, Located[]>();
  for (const file of index.files()) {
    const source = index.source(file);
    const types =
      source === undefined ? [] : source.classes.map((type) => ({ file, source, type }));
    for (const found of types) {
      byName.set(found.type.name, [...(byName.get(found.type.name) ?? []), found]);
    }
  }
  return byName;
}

export function endingCalls(index: SourceIndex, configured: readonly string[]): EndingCalls {
  const byName = classIndex(index);
  const listed = owners(configured);
  const known = new Map<Member, boolean>();

  function lineage(start: Located): Lineage {
    const classes: Located[] = [];
    const outside: string[] = [];
    const pending = [start];
    for (let next = pending.pop(); next !== undefined; next = pending.pop()) {
      if (classes.some((seen) => seen.type === next?.type)) {
        continue;
      }
      classes.push(next);
      const written = EXTENDS.exec(next.source.clean.slice(next.type.start, next.type.open))?.[1];
      const inSource = byName.get(written?.split('.').at(-1) ?? '') ?? [];
      pending.push(...inSource);
      outside.push(
        ...(written === undefined || inSource.length > 0 ? [] : qualified(next.source, written)),
      );
    }
    return { classes, outside };
  }

  function listedEnds(owner: string, name: string, callers: readonly Located[]): boolean {
    const play =
      owner === PLAY_OWNER &&
      PLAY_ENDING_CALLS.has(name) &&
      !callers.some(({ source }) => PLAY_2.test(source.clean));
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

  function declaredEnds(lineageOf: Lineage, name: string): boolean | undefined {
    const declaring = lineageOf.classes.find(({ type }) => declared(type, name).length > 0);
    return declaring === undefined
      ? undefined
      : declared(declaring.type, name).every((member) => memberEnds(declaring, member));
  }

  function unqualifiedEnds({ file, source, at }: At, name: string): boolean {
    const enclosing = source.classes
      .filter((type) => type.start <= at && at <= type.end)
      .sort((left, right) => right.start - left.start);
    for (const type of enclosing) {
      const found = lineage({ file, source, type });
      const own = declaredEnds(found, name);
      if (own !== undefined) {
        return own;
      }
      if (found.outside.some((owner) => listedEnds(owner, name, found.classes))) {
        return true;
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
    const classes = byName.get(receiver.slice(receiver.lastIndexOf('.') + 1)) ?? [];
    if (classes.length > 0) {
      return classes.every((type) => declaredEnds(lineage(type), name) === true);
    }
    const caller = place.source.classes.filter(
      (type) => type.start <= place.at && place.at <= type.end,
    );
    const callers = caller.map((type) => ({ file: place.file, source: place.source, type }));
    return qualified(place.source, receiver).some((owner) => listedEnds(owner, name, callers));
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
    return receiver === undefined || OWN_RECEIVERS.has(receiver)
      ? unqualifiedEnds(place, name)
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
