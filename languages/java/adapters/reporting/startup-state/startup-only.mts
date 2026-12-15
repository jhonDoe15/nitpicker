import { readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder as projectFilesUnderUntyped } from '../../../../../shared/project-files/project-files.mts';
import { javaOutline, type Member, type OutlineType } from '../../../messages/java-members.mts';
import { collectionUseAllowed, changesOnRead } from '../source-facts/collection-uses.mts';
import { lastCode, offsetOfLine } from '../source-facts/java-model.mts';
import { sourceIndex, type IndexRoots } from '../source-facts/source-index.mts';
import { lambdasOf, namedTypeAt, type Span } from './deferred-code.mts';
import {
  annotationsOf,
  bodyStart,
  declaresSeveral,
  hasSupertypes,
  memberHeader,
  namesOf,
  typeHeader,
  type Annotation,
  type Names,
} from './java-type-names.mts';

const projectFilesUnder: (root: string) => string[] = projectFilesUnderUntyped;

/**
 * Which code of a project runs only during one-shot startup, read from every source of every
 * module. Startup code is the static initialisation of a class, which counts only for that
 * class's own fields, and a start hook, which runs before any request and counts for any state.
 * A start hook is one of two shapes, and anything the sources cannot close disqualifies it:
 * - a `@PostConstruct` method with no other annotation, in a class whose only annotations are
 *   Spring stereotypes (a singleton created eagerly while the context starts) and inert ones,
 *   that extends and implements nothing;
 * - the job method of a Play job class whose only annotation is a synchronous
 *   `@OnApplicationStart`, which Play runs once before it serves the first request.
 * In both, no source of the project may call the method by name, construct or extend the class,
 * or let `this` escape the class.
 */
export type StartupFacts = {
  /** Whether the code on the line runs only inside start hooks. */
  readonly atStartup: (file: string, line: number) => boolean;
  /**
   * Whether the private static collection declared on the line is changed only at startup: every
   * use of it outside startup code is a read-only call, and startup code uses it.
   */
  readonly mutatedOnlyAtStartup: (file: string, line: number) => boolean;
};

/** Startup code's kind: a hook, or the static initialisation of the type it names. */
type Owner = 'hook' | OutlineType;
type FileFacts = {
  readonly file: string;
  readonly clean: string;
  readonly names: Names;
  readonly types: readonly OutlineType[];
  readonly lambdas: readonly Span[];
  /** How many times each method name is called or referenced in the file. */
  readonly calls: ReadonlyMap<string, number>;
};
type Project = {
  readonly files: ReadonlyMap<string, FileFacts>;
  readonly allCalls: ReadonlyMap<string, number>;
  /** The sources that are not Java, such as Kotlin, which may call or construct Java code. */
  readonly others: readonly string[];
  /** Whether each method is a start hook, worked out once. */
  readonly hooks: Map<Member, boolean>;
};

const HOOK = 'hook';
const CALL = /(?<![\w$])([A-Za-z_$][\w$]*)\s*\(|::\s*([A-Za-z_$][\w$]*)/gu;
const POST_CONSTRUCT = ['javax.annotation.PostConstruct', 'jakarta.annotation.PostConstruct'];
const STARTUP_JOB = 'play.jobs.OnApplicationStart';
const JOB_METHODS = new Set(['doJob', 'doJobWithResult']);
/** The job runs before the first request only when it is not asynchronous. */
const SYNCHRONOUS_JOB = new Set(['', '()', '(async=false)']);
/** Spring stereotypes: each makes a singleton bean that the context creates as it starts. */
const STEREOTYPES = new Set([
  ...['Component', 'Service', 'Repository', 'Controller'].map(
    (name) => `org.springframework.stereotype.${name}`,
  ),
  'org.springframework.context.annotation.Configuration',
  'org.springframework.web.bind.annotation.RestController',
  'org.springframework.web.bind.annotation.ControllerAdvice',
  'org.springframework.web.bind.annotation.RestControllerAdvice',
  'org.springframework.boot.autoconfigure.SpringBootApplication',
]);
/** Annotations that change neither how many instances a class has nor when they are made. */
const INERT = new Set(['SuppressWarnings', 'Deprecated']);
/** `this` used as a value rather than to reach a member: passed, stored or referenced. */
const ESCAPING_THIS = /(?<![\w$])this(?![\w$])(?!\s*\.)/u;

function contains(range: { start?: number; end?: number | undefined }, offset: number): boolean {
  return Number(range.start) <= offset && offset <= Number(range.end);
}

function isAny(annotation: Annotation, names: readonly string[] | ReadonlySet<string>): boolean {
  return annotation.qualified.some((name) => [...names].includes(name));
}

function matches(text: string, pattern: string): boolean {
  return new RegExp(pattern, 'u').test(text);
}

function escaped(name: string): string {
  return name.replaceAll('$', '\\$');
}

/**
 * Each called or referenced name of a file, outside method headers, with its count. A method
 * reference counts as a call: it may be invoked anywhere, later.
 */
function callsOf(clean: string, types: readonly OutlineType[]): Map<string, number> {
  const headers = types
    .flatMap((type) => type.members.filter((member) => member.kind === 'method'))
    .map((member) => ({ start: member.start, end: bodyStart(clean, member) }));
  const calls = new Map<string, number>();
  for (const match of clean.matchAll(CALL)) {
    const name = String(match[1] ?? match[2]);
    if (!headers.some((header) => contains(header, match.index))) {
      calls.set(name, (calls.get(name) ?? 0) + 1);
    }
  }
  return calls;
}

/** Whether any source of the project calls the method, or constructs or extends the class. */
function reachedByCode(project: Project, facts: FileFacts, type: OutlineType, member: Member) {
  const name = String(member.name);
  const isPrivate = /\bprivate\b/u.test(memberHeader(facts.clean, member));
  const calls = isPrivate ? facts.calls : project.allCalls;
  const [method, owner] = [escaped(name), escaped(type.name)];
  const word = (text: string) => `(?<![\\w$])${text}(?![\\w$])`;
  const built = `(?:\\bnew|\\bextends)\\s+(?:[\\w$]+\\s*\\.\\s*)*${word(owner)}`;
  const made = `${built}|${word(owner)}\\s*::\\s*new\\b`;
  return (
    (calls.get(name) ?? 0) > 0 ||
    [...project.files.values()].some((file) => matches(file.clean, made)) ||
    project.others.some((text) => matches(text, `${word(method)}|${word(owner)}\\s*\\(|${made}`))
  );
}

function isHookShape(facts: FileFacts, type: OutlineType, member: Member): boolean {
  const header = typeHeader(facts.clean, type);
  const own = annotationsOf(memberHeader(facts.clean, member), facts.names);
  const onType = annotationsOf(header, facts.names);
  const [job, ...more] = onType;
  const postConstruct =
    own.length === 1 &&
    own.every((annotation) => isAny(annotation, POST_CONSTRUCT)) &&
    !hasSupertypes(header) &&
    onType.some((annotation) => isAny(annotation, STEREOTYPES)) &&
    onType.every((annotation) => isAny(annotation, STEREOTYPES) || INERT.has(annotation.simple));
  const startupJob =
    JOB_METHODS.has(String(member.name)) &&
    own.every((annotation) => annotation.simple === 'Override') &&
    job !== undefined &&
    more.length === 0 &&
    isAny(job, [STARTUP_JOB]) &&
    SYNCHRONOUS_JOB.has(job.args);
  return (
    type.kind === 'class' &&
    (postConstruct || startupJob) &&
    !ESCAPING_THIS.test(facts.clean.slice(Number(type.start), type.end))
  );
}

function isStartHook(project: Project, facts: FileFacts, type: OutlineType, member: Member) {
  const known = project.hooks.get(member);
  if (known !== undefined) {
    return known;
  }
  const hook = isHookShape(facts, type, member) && !reachedByCode(project, facts, type, member);
  project.hooks.set(member, hook);
  return hook;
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
  return member.kind === 'method' && isStartHook(project, facts, type, member) ? HOOK : undefined;
}

/** Every source file under the roots that is not Java, read once. */
function otherSources({ projectRoot, sourceRoots }: IndexRoots): string[] {
  const files = new Set(
    sourceRoots.flatMap((root) => projectFilesUnder(path.resolve(projectRoot, root))),
  );
  return [...files]
    .filter((file) => !file.endsWith('.java'))
    .map((file) => readFileSync(file, 'utf8'));
}

function projectOf(roots: IndexRoots): Project {
  const index = sourceIndex(roots);
  const files = new Map<string, FileFacts>();
  const allCalls = new Map<string, number>();
  for (const file of index.files()) {
    const clean = String(index.source(file)?.clean);
    const types = javaOutline(clean);
    const calls = callsOf(clean, types);
    files.set(file, {
      file,
      clean,
      names: namesOf(clean),
      types,
      lambdas: lambdasOf(clean),
      calls,
    });
    for (const [name, count] of calls) {
      allCalls.set(name, (allCalls.get(name) ?? 0) + count);
    }
  }
  return { files, allCalls, others: otherSources(roots), hooks: new Map<Member, boolean>() };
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
  if (type === undefined || field?.isStatic !== true) {
    return false;
  }
  const header = memberHeader(facts.clean, field);
  const initializer = facts.clean.slice(bodyStart(facts.clean, field), field.end);
  if (
    !/\bprivate\b/u.test(header) ||
    declaresSeveral(facts.clean, field) ||
    changesOnRead(initializer)
  ) {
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
    placed.every(({ at, startup }) => collectionUseAllowed(facts.clean, at, name.length, startup))
  );
}

/** Whether a lambda, or an anonymous or local class, starts or ends within the span of a line. */
function deferredWithin(facts: FileFacts, first: number, last: number): boolean {
  const starts = facts.types.map((type) => [Number(type.start), Number(type.start)] as const);
  return [...facts.lambdas, ...starts].some(([start, end]) => start <= last && first <= end);
}

function startupFacts(roots: IndexRoots): StartupFacts {
  const project = projectOf(roots);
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

/** The startup facts of a run's sources, read the first time they are asked for and then kept. */
export function lazyStartupFacts(roots: IndexRoots): () => StartupFacts {
  let facts: StartupFacts | undefined;
  return () => {
    facts ??= startupFacts(roots);
    return facts;
  };
}
