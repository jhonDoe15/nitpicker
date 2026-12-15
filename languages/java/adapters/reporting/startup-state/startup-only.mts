import { javaOutline, type Member, type OutlineType } from '../../../messages/java-members.mts';
import { lastCode, offsetOfLine } from '../source-facts/java-model.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';
import { lambdasOf, namedTypeAt, type Span } from './deferred-code.mts';
import {
  annotationsOf,
  bodyStart,
  memberHeader,
  namesOf,
  qualifiedName,
} from './java-type-names.mts';
import { isStartHook, type HookFile, type HookProject, type Located } from './start-hooks.mts';
import { collectionUseAllowed } from '../source-facts/collection-uses.mts';

/**
 * Which code of a project runs only during one-shot startup, read from the sources of every
 * module. Startup code is a start hook (see `start-hooks.mts`), the static initialisation of a
 * class, and a private method with no annotation and no method reference whose every call site
 * in its file is startup code of one kind.
 * Class initialisation publishes only the state of the class being initialised, so it counts
 * only for that class's own fields; a hook runs before any request and counts for any state.
 * Anything the sources cannot close is not startup code: lambdas, anonymous and local classes,
 * constructors, and methods other code or a framework may call.
 */
export type StartupFacts = {
  /** Whether the code on the line runs only inside start hooks. */
  readonly atStartup: (file: string, line: number) => boolean;
  /**
   * Whether the private static collection declared on the line is changed only at startup: every
   * use of it outside startup code is a call of a read-only method, and startup code uses it.
   */
  readonly mutatedOnlyAtStartup: (file: string, line: number) => boolean;
};

/** Startup code's kind: a hook, or the static initialisation of the type it names. */
type Owner = 'hook' | OutlineType;
type FileFacts = HookFile & {
  readonly types: readonly OutlineType[];
  readonly lambdas: readonly Span[];
  /** The owner of each private method name whose every call site is startup code of one kind. */
  readonly helpers: Map<string, Owner>;
};
type Project = HookProject & {
  readonly files: ReadonlyMap<string, FileFacts>;
  /** Whether each method is a start hook, worked out once. */
  readonly hooks: Map<Member, boolean>;
};

const HOOK = 'hook';
const CALL = /(?<![\w$])([A-Za-z_$][\w$]*)\s*\(|::\s*([A-Za-z_$][\w$]*)/gu;

/** Whether a member or a range holds an offset; one whose end is unknown holds nothing. */
function contains(range: { start: number; end?: number | undefined }, offset: number): boolean {
  return range.start <= offset && offset <= Number(range.end);
}

function methods(facts: { readonly types: readonly OutlineType[] }): Member[] {
  return facts.types.flatMap((type) => type.members.filter((member) => member.kind === 'method'));
}

/**
 * Each called or referenced name of a file, outside method headers, with the offsets of its call
 * sites. A method reference may be invoked anywhere, later, so its site is -1: no startup code.
 */
function callSites(clean: string, types: readonly OutlineType[]): Map<string, number[]> {
  const headers = methods({ types }).map((member) => ({
    start: member.start,
    end: bodyStart(clean, member),
  }));
  const sites = new Map<string, number[]>();
  for (const match of clean.matchAll(CALL)) {
    const [, called, referenced] = match;
    const name = String(called ?? referenced);
    if (!headers.some((header) => contains(header, match.index))) {
      sites.set(name, [...(sites.get(name) ?? []), called === undefined ? -1 : match.index]);
    }
  }
  return sites;
}

function ownerOf(project: Project, facts: FileFacts, offset: number): Owner | undefined {
  const type = namedTypeAt(facts.types, offset);
  const member = type?.members.find((candidate) => contains(candidate, offset));
  if (
    type === undefined ||
    member === undefined ||
    offset <= bodyStart(facts.clean, member) ||
    facts.lambdas.some(([start, end]) => start < offset && offset <= end)
  ) {
    return undefined;
  }
  if (member.kind === 'static-block' || (member.kind === 'field' && member.isStatic)) {
    return type;
  }
  if (member.kind !== 'method') {
    return undefined;
  }
  const hook = project.hooks.get(member) ?? isStartHook(project, { facts, type }, member);
  project.hooks.set(member, hook);
  return hook ? HOOK : facts.helpers.get(String(member.name));
}

/** The private method names of a file a call site may stand for, with no annotation on any. */
function helperNames(facts: FileFacts): string[] {
  const all = methods(facts);
  return [...new Set(all.map((member) => String(member.name)))].filter((name) =>
    all
      .filter((member) => member.name === name)
      .every((member) => {
        const header = memberHeader(facts.clean, member);
        return /\bprivate\b/u.test(header) && annotationsOf(header, facts.names).length === 0;
      }),
  );
}

/** Grows each file's startup helpers until no private method joins. */
function growHelpers(project: Project, facts: FileFacts, sites: Map<string, number[]>): void {
  const names = helperNames(facts);
  let grown = true;
  while (grown) {
    grown = false;
    for (const name of names.filter((candidate) => !facts.helpers.has(candidate))) {
      const owners = (sites.get(name) ?? []).map((offset) => ownerOf(project, facts, offset));
      const [first] = owners;
      if (first !== undefined && owners.every((owner) => owner === first)) {
        facts.helpers.set(name, first);
        grown = true;
      }
    }
  }
}

function projectOf(index: SourceIndex): Project {
  const files = new Map<string, FileFacts>();
  const types = new Map<string, Located>();
  const calls = new Map<string, Map<string, number>>();
  const allCalls = new Map<string, number>();
  const sites: [FileFacts, Map<string, number[]>][] = [];
  for (const file of index.files()) {
    const clean = String(index.source(file)?.clean);
    const outline = javaOutline(clean);
    const facts = { file, clean, names: namesOf(clean), types: outline, lambdas: lambdasOf(clean) };
    const own = { ...facts, helpers: new Map<string, Owner>() };
    files.set(file, own);
    for (const type of outline.filter((candidate) => candidate.kind !== 'anonymous')) {
      types.set(qualifiedName(facts.names.pkg, type), { facts: own, type });
    }
    const found = callSites(clean, outline);
    sites.push([own, found]);
    calls.set(file, new Map([...found].map(([name, at]) => [name, at.length])));
    for (const [name, at] of found) {
      allCalls.set(name, (allCalls.get(name) ?? 0) + at.length);
    }
  }
  const project = { files, types, calls, allCalls, hooks: new Map<Member, boolean>() };
  for (const [facts, found] of sites) {
    growHelpers(project, facts, found);
  }
  return project;
}

function firstCode(clean: string, line: number): number {
  const start = offsetOfLine(clean, line);
  const found = clean.slice(start).search(/\S/u);
  return found === -1 ? start : start + found;
}

/** Whether the private static collection field is used only as `collection-uses.mts` allows. */
function filledAtStartup(project: Project, facts: FileFacts, offset: number): boolean {
  const type = namedTypeAt(facts.types, offset);
  const field = type?.members.find((member) => member.kind === 'field' && contains(member, offset));
  const header = field === undefined ? '' : memberHeader(facts.clean, field);
  if (type === undefined || field?.isStatic !== true || !/\bprivate\b/u.test(header)) {
    return false;
  }
  const name = String(field.name);
  const uses = [
    ...facts.clean.matchAll(
      new RegExp(`(?<![\\w$])${name.replaceAll('$', '\\$')}(?![\\w$])`, 'gu'),
    ),
  ]
    .map((match) => match.index)
    .filter((at) => !contains({ start: field.start, end: bodyStart(facts.clean, field) }, at));
  const placed = uses.map((at) => {
    const owner = ownerOf(project, facts, at);
    return { at, startup: owner === HOOK || owner === type };
  });
  return (
    placed.some(({ startup }) => startup) &&
    placed.every(({ at, startup }) => collectionUseAllowed(facts.clean, at + name.length, startup))
  );
}

/** Whether a lambda, or an anonymous or local class, starts or ends within the span of a line. */
function deferredWithin(facts: FileFacts, first: number, last: number): boolean {
  const starts = facts.types.map((type) => [Number(type.start), Number(type.start)] as const);
  return [...facts.lambdas, ...starts].some(([start, end]) => start <= last && first <= end);
}

export function startupFacts(index: SourceIndex): StartupFacts {
  const project = projectOf(index);
  return {
    atStartup(file, line) {
      const facts = project.files.get(file);
      if (facts === undefined) {
        return false;
      }
      const first = firstCode(facts.clean, line);
      const last = lastCode(facts.clean, line);
      return (
        [first, last].every((offset) => ownerOf(project, facts, offset) === HOOK) &&
        !deferredWithin(facts, first, last)
      );
    },
    mutatedOnlyAtStartup(file, line) {
      const facts = project.files.get(file);
      return facts !== undefined && filledAtStartup(project, facts, firstCode(facts.clean, line));
    },
  };
}
