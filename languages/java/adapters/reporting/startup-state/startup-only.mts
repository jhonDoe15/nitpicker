import { readFileSync } from 'node:fs';
import { pathInside } from '../../review-rules/java-sources.mts';
import {
  javaOutline,
  type Member,
  type OutlineType,
} from '../../../source/frames/java-members.mts';
import {
  collectionUseAllowed,
  enumsOf,
  holdsImmutables,
} from '../source-facts/collection-uses.mts';
import { lastCode } from '../source-facts/java-model.mts';
import { sourceIndex, type IndexRoots } from '../source-facts/source-index.mts';
import { callsOf, classLiterals, madeNames, otherWords, type Place } from './code-references.mts';
import { handsOff, lambdasOf, namedTypeAt, type LambdaBody } from './deferred-code.mts';
import {
  annotationsOf,
  bodyStart,
  hasSupertypes,
  memberHeader,
  namesOf,
  typeHeader,
  type Annotation,
  type Names,
} from './java-type-names.mts';
import { isPluginStartShape, isStartJobShape } from './plugin-hooks.mts';
import { isMadeOnlyBy, writesConfiguredValue, writesOwnStatic } from './writes/static-writes.mts';
import { INERT, fieldOffset, firstCode, isPlainPrivateField } from './writes/startup-fields.mts';

/**
 * Which code of a project runs only during one-shot startup: a class's static initialisation and
 * the private constructor of a class only that initialisation creates, for its own fields, and a
 * start hook, either a Play 1 plugin's or application-start job's method or a lone
 * `@PostConstruct` on a plain Spring stereotype bean that no source calls, constructs, extends,
 * names by a class literal or lets `this` escape from, and that hands no work to another thread.
 * The Java preset docs list every condition.
 */
export type StartupFacts = {
  /** Whether the line runs only at startup, or gives its field the value the settings hold. */
  readonly atStartup: (file: string, line: number) => boolean;
  /**
   * Whether the private static collection declared on the line, at the column when one is known,
   * is changed only at startup: every use of it outside startup code is a read-only call, and
   * startup code uses it. A line that starts more than one field, with no column, is not.
   */
  readonly mutatedOnlyAtStartup: (file: string, line: number, column?: number) => boolean;
};

type Owner = 'hook' | OutlineType;
type HookSite = { readonly type: OutlineType; readonly member: Member };
type FileFacts = {
  readonly file: string;
  readonly clean: string;
  readonly names: Names;
  readonly types: readonly OutlineType[];
  readonly lambdas: readonly LambdaBody[];
  readonly calls: ReadonlyMap<string, number>;
};
type Project = {
  readonly files: ReadonlyMap<string, FileFacts>;
  readonly allCalls: ReadonlyMap<string, number>;
  readonly built: ReadonlySet<string>;
  readonly literals: ReadonlyMap<string, readonly Place[]>;
  readonly otherWords: ReadonlySet<string>;
  readonly hooks: Map<Member, boolean>;
};

const HOOK = 'hook';
const POST_CONSTRUCT = ['javax.annotation.PostConstruct', 'jakarta.annotation.PostConstruct'];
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
const ESCAPING_THIS = /(?<![\w$])this(?![\w$])(?!\s*\.)/u;
const IDENTIFIER = /[\w$]+/gu;

function contains(range: { start: number; end?: number | undefined }, offset: number): boolean {
  return range.start <= offset && offset <= Number(range.end);
}

function isAny(annotation: Annotation, names: readonly string[] | ReadonlySet<string>): boolean {
  return annotation.qualified.some((name) => [...names].includes(name));
}

function reachedByCode(project: Project, facts: FileFacts, { type, member }: HookSite) {
  const name = String(member.name);
  const isPrivate = /\bprivate\b/u.test(memberHeader(facts.clean, member));
  const calls = isPrivate ? facts.calls : project.allCalls;
  return (
    (calls.get(name) ?? 0) > 0 ||
    project.built.has(type.name) ||
    (project.literals.get(type.name) ?? []).some(
      (place) => place.file !== facts.file || !contains(type, place.at),
    ) ||
    project.otherWords.has(name) ||
    project.otherWords.has(type.name)
  );
}

function isHookShape(facts: FileFacts, type: OutlineType, member: Member): boolean {
  const header = typeHeader(facts.clean, type);
  const own = annotationsOf(memberHeader(facts.clean, member), facts.names);
  const onType = annotationsOf(header, facts.names);
  return (
    type.kind === 'class' &&
    own.length === 1 &&
    own.every((annotation) => isAny(annotation, POST_CONSTRUCT)) &&
    !hasSupertypes(header) &&
    onType.some((annotation) => isAny(annotation, STEREOTYPES)) &&
    onType.every((annotation) => isAny(annotation, STEREOTYPES) || INERT.has(annotation.simple)) &&
    !ESCAPING_THIS.test(facts.clean.slice(type.start, type.end)) &&
    !handsOff(facts, { start: bodyStart(facts.clean, member), end: Number(member.end) })
  );
}

function isStartHook(project: Project, facts: FileFacts, { type, member }: HookSite) {
  const known = project.hooks.get(member);
  if (known !== undefined) {
    return known;
  }
  const hook =
    [isHookShape, isPluginStartShape, isStartJobShape].some((shape) =>
      shape(facts, type, member),
    ) && !reachedByCode(project, facts, { type, member });
  project.hooks.set(member, hook);
  return hook;
}

function isOutsideBody(facts: FileFacts, member: Member, offset: number): boolean {
  return (
    offset <= bodyStart(facts.clean, member) ||
    facts.lambdas.some(([start, end]) => start < offset && offset <= end)
  );
}

function isStaticInitializer(member: Member): boolean {
  return member.kind === 'static-block' || (member.kind === 'field' && member.isStatic);
}

function inOwnInitializer(facts: FileFacts, type: OutlineType, offset: number): boolean {
  const member = type.members.find((candidate) => contains(candidate, offset));
  return (
    namedTypeAt(facts.types, offset) === type &&
    member !== undefined &&
    isStaticInitializer(member) &&
    !isOutsideBody(facts, member, offset)
  );
}

function isOnlyInstanceConstructor(facts: FileFacts, type: OutlineType, member: Member): boolean {
  return (
    member.kind === 'constructor' &&
    isMadeOnlyBy(facts, type, (offset) => inOwnInitializer(facts, type, offset))
  );
}

function runsAtInitialization(facts: FileFacts, type: OutlineType, member: Member): boolean {
  return isStaticInitializer(member) || isOnlyInstanceConstructor(facts, type, member);
}

function ownerOf(project: Project, facts: FileFacts, offset: number): Owner | undefined {
  const type = namedTypeAt(facts.types, offset);
  const member = type?.members.find((candidate) => contains(candidate, offset));
  if (type === undefined || member === undefined || isOutsideBody(facts, member, offset)) {
    return undefined;
  }
  if (runsAtInitialization(facts, type, member)) {
    return type;
  }
  return member.kind === 'method' && isStartHook(project, facts, { type, member })
    ? HOOK
    : undefined;
}

function fileFacts(file: string, clean: string): FileFacts {
  const types = javaOutline(clean);
  return {
    file,
    clean,
    names: namesOf(clean),
    types,
    lambdas: lambdasOf(clean),
    calls: callsOf(clean, types),
  };
}

function totalCounts(counts: readonly ReadonlyMap<string, number>[]): Map<string, number> {
  const total = new Map<string, number>();
  for (const [name, count] of counts.flatMap((map) => [...map])) {
    total.set(name, (total.get(name) ?? 0) + count);
  }
  return total;
}

function projectOf(roots: IndexRoots): Project {
  const index = sourceIndex(roots);
  const all = index.files().map((file) => fileFacts(file, String(index.source(file)?.clean)));
  return {
    files: new Map(all.map((facts) => [facts.file, facts])),
    allCalls: totalCounts(all.map((facts) => facts.calls)),
    built: new Set(all.flatMap((facts) => madeNames(facts.clean))),
    literals: classLiterals(all),
    otherWords: otherWords(roots),
    hooks: new Map(),
  };
}

function filledAtStartup(project: Project, facts: FileFacts, offset: number): boolean {
  const type = namedTypeAt(facts.types, offset);
  const field = type?.members.find((member) => member.kind === 'field' && contains(member, offset));
  if (type === undefined || field?.isStatic !== true) {
    return false;
  }
  const header = memberHeader(facts.clean, field);
  if (!isPlainPrivateField({ facts, type, field }, header)) {
    return false;
  }
  const immutables = holdsImmutables(header, enumsOf(facts.types));
  const name = String(field.name);
  const uses = [...facts.clean.matchAll(IDENTIFIER)]
    .filter(([word]) => word === name)
    .map((match) => match.index)
    .filter((at) => !contains({ start: field.start, end: bodyStart(facts.clean, field) }, at));
  const placed = uses.map((at) => {
    const owner = ownerOf(project, facts, at);
    return { at, atStartup: owner === HOOK || owner === type };
  });
  return (
    placed.some(({ atStartup }) => atStartup) &&
    placed.every(({ at, atStartup }) =>
      collectionUseAllowed(facts.clean, { at, length: name.length }, { atStartup, immutables }),
    )
  );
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
      const type = namedTypeAt(facts.types, first);
      const owners = [first, lastCode(facts.clean, line)].map((at) => ownerOf(project, facts, at));
      return (
        owners.every((owner) => owner === HOOK) ||
        (type !== undefined &&
          ((owners.every((owner) => owner === type) && writesOwnStatic(facts, { type, line })) ||
            writesConfiguredValue(
              facts,
              readFileSync(pathInside(roots.projectRoot, file), 'utf8'),
              { type, line },
            )))
      );
    },
    mutatedOnlyAtStartup(file, line, column) {
      const facts = project.files.get(file);
      if (facts === undefined) {
        return false;
      }
      const offset = fieldOffset(facts, line, column);
      return offset !== undefined && filledAtStartup(project, facts, offset);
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
