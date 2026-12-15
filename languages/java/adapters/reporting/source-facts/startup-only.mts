import { javaOutline, type Member, type OutlineType } from '../../../messages/java-members.mts';
import { closing, lastCode, offsetOfLine } from './java-model.mts';
import type { SourceIndex } from './source-index.mts';
import { escapeRegExp as escapeRegExpUntyped } from '../../../../../shared/paths/glob.mts';

const escapeRegExp: (value: string) => string = escapeRegExpUntyped;

/**
 * Which code of a project runs only during one-shot startup, read from the sources: class
 * initialisation (static blocks and static field initialisers), a framework lifecycle
 * hook that runs once before the application serves anything, and any method or constructor whose
 * every call site is itself startup code. State written only there and read afterwards is
 * published by that ordering, so the concurrency rules that report shared writes read this one
 * fact instead of each guessing at it. Code inside a lambda or an anonymous class may run later on
 * another thread, so it never counts as startup code, and neither does a method that overrides,
 * shares its name with another declared method, or is referenced as a method reference.
 */
export type StartupFacts = {
  /** Whether the code at the line runs only during startup. */
  readonly atStartup: (file: string, line: number) => boolean;
  /**
   * Whether the private static field declared at the line is changed only by startup code: every
   * call of a collection mutator on it in its class is startup code, and there is at least one.
   */
  readonly mutatedOnlyAtStartup: (file: string, line: number) => boolean;
};

type Hook = { readonly type: string; readonly methods: readonly string[] };
type Context = { readonly root: boolean; readonly key: string | undefined };
type Span = readonly [number, number];
type Names = {
  readonly pkg: string;
  readonly imports: ReadonlyMap<string, string>;
  readonly wildcards: readonly string[];
};
type FileFacts = {
  readonly clean: string;
  readonly types: readonly OutlineType[];
  readonly lambdas: readonly Span[];
  readonly names: Names;
};
type Located = { readonly facts: FileFacts; readonly type: OutlineType };
type Project = {
  readonly files: ReadonlyMap<string, FileFacts>;
  readonly types: ReadonlyMap<string, Located>;
  /** Whether each method is a startup hook, worked out once. */
  readonly hooks: Map<Member, boolean>;
};

/** Interface and superclass methods a framework calls once, on its startup thread. */
const HOOKS: readonly Hook[] = [
  { type: 'org.springframework.beans.factory.InitializingBean', methods: ['afterPropertiesSet'] },
  {
    type: 'org.springframework.beans.factory.SmartInitializingSingleton',
    methods: ['afterSingletonsInstantiated'],
  },
  { type: 'org.springframework.boot.CommandLineRunner', methods: ['run'] },
  { type: 'org.springframework.boot.ApplicationRunner', methods: ['run'] },
  { type: 'javax.servlet.ServletContextListener', methods: ['contextInitialized'] },
  { type: 'jakarta.servlet.ServletContextListener', methods: ['contextInitialized'] },
  {
    type: 'play.PlayPlugin',
    methods: ['onLoad', 'onConfigurationRead', 'onApplicationStart', 'afterApplicationStart'],
  },
];
const HOOK_ANNOTATIONS: readonly string[] = [
  'javax.annotation.PostConstruct',
  'jakarta.annotation.PostConstruct',
];
/** A Play job class with this annotation runs its job method once, when the application starts. */
const STARTUP_JOB: Hook = {
  type: 'play.jobs.OnApplicationStart',
  methods: ['doJob', 'doJobWithResult'],
};
const MAX_SUPERTYPE_DEPTH = 8;
const ROOT: Context = { root: true, key: undefined };
const LATER: Context = { root: false, key: undefined };
const NEW = 'new:';
const MUTATORS = [
  'add',
  'addAll',
  'addFirst',
  'addLast',
  'clear',
  'compute',
  'computeIfAbsent',
  'merge',
  'offer',
  'poll',
  'pop',
  'push',
  'put',
  'putAll',
  'putIfAbsent',
  'remove',
  'removeIf',
  'replaceAll',
  'sort',
].join('|');
const PRIVATE = /\bprivate\b/u;

const PACKAGE = /^\s*package\s+([\w$.]+)\s*;/mu;
const IMPORT = /^\s*import\s+([\w$.]+?)(\.\*)?\s*;/gmu;
const ANNOTATION = /@\s*([\w$.]+)/gu;
const GENERIC = /<[^<>]*>/gu;
const EXTENDS = /\bextends\s+(.*?)(?=\bimplements\b|$)/su;
const IMPLEMENTS = /\bimplements\s+(.*)$/su;
const OVERRIDE = /@\s*(?:java\s*\.\s*lang\s*\.\s*)?Override\b/u;
const ARROW = /->/gu;
const SWITCH_RULE = /\b(?:case|default)\b/u;
const CONSTRUCTION = /\bnew\s+([A-Za-z_$][\w$.]*)\s*(?:<[^()]*?>)?\s*\(/gu;
const CALL = /(?<![\w$])([A-Za-z_$][\w$]*)\s*\(/gu;
const REFERENCE = /(?:([A-Za-z_$][\w$]*)\s*)?::\s*([A-Za-z_$][\w$]*)/gu;
const NOT_CALLS = new Set([
  'assert',
  'catch',
  'do',
  'else',
  'for',
  'if',
  'instanceof',
  'new',
  'return',
  'super',
  'switch',
  'synchronized',
  'this',
  'throw',
  'try',
  'while',
  'yield',
]);
const DEPTH: Readonly<Record<string, number>> = {
  '(': 1,
  '[': 1,
  '{': 1,
  ')': -1,
  ']': -1,
  '}': -1,
};

function namesOf(clean: string): Names {
  const imports = new Map<string, string>();
  const wildcards: string[] = [];
  for (const [, name = '', star] of clean.matchAll(IMPORT)) {
    if (star === undefined) {
      imports.set(name.slice(name.lastIndexOf('.') + 1), name);
    } else {
      wildcards.push(name);
    }
  }
  return { pkg: PACKAGE.exec(clean)?.[1] ?? '', imports, wildcards };
}

/** The qualified names a type name written in a file can stand for. */
function candidates(names: Names, written: string): string[] {
  const name = written.replaceAll(/\s/gu, '');
  const imported = names.imports.get(name);
  if (name.includes('.') || imported !== undefined) {
    return [imported ?? name];
  }
  const local = names.pkg === '' ? name : `${names.pkg}.${name}`;
  return [local, ...names.wildcards.map((prefix) => `${prefix}.${name}`)];
}

function lambdaEnd(clean: string, from: number): number {
  const start = clean.slice(from).search(/\S/u) + from;
  if (clean[start] === '{') {
    return closing(clean, start);
  }
  let depth = 0;
  for (let at = start; at < clean.length; at += 1) {
    const character = clean.charAt(at);
    depth += DEPTH[character] ?? 0;
    if (depth < 0 || (depth === 0 && (character === ',' || character === ';'))) {
      return at;
    }
  }
  return clean.length;
}

function statementBefore(clean: string, offset: number): string {
  const before = clean.slice(0, offset);
  const cut = Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}'));
  return before.slice(cut + 1);
}

/** The bodies of the lambdas of a file; a switch rule's arrow is not one. */
function lambdasOf(clean: string): Span[] {
  return [...clean.matchAll(ARROW)]
    .filter((match) => !SWITCH_RULE.test(statementBefore(clean, match.index)))
    .map((match) => [match.index, lambdaEnd(clean, match.index + 2)] as const);
}

function factsOf(clean: string): FileFacts {
  return { clean, types: javaOutline(clean), lambdas: lambdasOf(clean), names: namesOf(clean) };
}

function contains(range: { start?: number; end?: number | undefined }, offset: number): boolean {
  return (range.start ?? 0) <= offset && offset <= (range.end ?? Number.POSITIVE_INFINITY);
}

/** Where the body or initializer of a member starts: its first `{` or `=` outside parentheses. */
function bodyStart(clean: string, member: Member): number {
  let depth = 0;
  const end = member.end ?? clean.length;
  for (let at = member.start; at < end; at += 1) {
    const character = clean.charAt(at);
    depth += character === '(' ? 1 : character === ')' ? -1 : 0;
    if (depth === 0 && (character === '{' || character === '=')) {
      return at;
    }
  }
  return end;
}

function typeHeader(clean: string, type: OutlineType): string {
  return statementBefore(clean, Number(type.start));
}

function annotationsOf(header: string, names: Names): string[] {
  return [...header.matchAll(ANNOTATION)].flatMap(([, name = '']) => candidates(names, name));
}

function withoutGenerics(text: string): string {
  const plain = text.replaceAll(GENERIC, '');
  return plain === text ? plain : withoutGenerics(plain);
}

function directSupertypes(header: string): string[] {
  const plain = withoutGenerics(header);
  const listed = [EXTENDS.exec(plain)?.[1], IMPLEMENTS.exec(plain)?.[1]];
  return listed
    .flatMap((list) => (list ?? '').split(','))
    .map((name) => name.trim())
    .filter(Boolean);
}

function qualifiedName(facts: FileFacts, type: OutlineType): string {
  const chain: string[] = [];
  for (let at: OutlineType | undefined = type; at !== undefined; at = at.parent) {
    chain.unshift(at.name);
  }
  return [facts.names.pkg, ...chain].filter(Boolean).join('.');
}

/** Every qualified name a type may extend or implement, through the project's own types. */
function supertypesOf(project: Project, located: Located, depth = 0): string[] {
  const { facts, type } = located;
  return directSupertypes(typeHeader(facts.clean, type)).flatMap((name) => {
    const found = candidates(facts.names, name);
    const own = found.map((candidate) => project.types.get(candidate)).find(Boolean);
    return own === undefined || depth >= MAX_SUPERTYPE_DEPTH
      ? found
      : [...found, ...supertypesOf(project, own, depth + 1)];
  });
}

function memberHeader(clean: string, member: Member): string {
  return clean.slice(member.start, bodyStart(clean, member));
}

/** Whether a framework calls the method once at startup: by its annotation or what it overrides. */
function isHook(project: Project, located: Located, member: Member): boolean {
  const { facts, type } = located;
  const name = String(member.name);
  const overridable = HOOKS.filter((hook) => hook.methods.includes(name));
  return (
    annotationsOf(memberHeader(facts.clean, member), facts.names).some((annotation) =>
      HOOK_ANNOTATIONS.includes(annotation),
    ) ||
    (STARTUP_JOB.methods.includes(name) &&
      annotationsOf(typeHeader(facts.clean, type), facts.names).includes(STARTUP_JOB.type)) ||
    (overridable.length > 0 &&
      supertypesOf(project, located).some((supertype) =>
        overridable.some((hook) => hook.type === supertype),
      ))
  );
}

function hookOnce(project: Project, located: Located, member: Member): boolean {
  const known = project.hooks.get(member) ?? isHook(project, located, member);
  project.hooks.set(member, known);
  return known;
}

function memberContext(project: Project, located: Located, member: Member): Context {
  const constructed = { root: false, key: `${NEW}${located.type.name}` };
  if (member.kind === 'method') {
    return hookOnce(project, located, member) ? ROOT : { root: false, key: member.name };
  }
  const root = member.kind === 'static-block' || (member.kind === 'field' && member.isStatic);
  return root ? ROOT : constructed;
}

/** The startup context of the code at an offset, `undefined` outside any body. */
function contextAt(project: Project, facts: FileFacts, offset: number): Context | undefined {
  const type = facts.types.filter((candidate) => contains(candidate, offset)).at(-1);
  if (type === undefined) {
    return undefined;
  }
  if (
    type.kind === 'anonymous' ||
    facts.lambdas.some(([start, end]) => start < offset && offset <= end)
  ) {
    return LATER;
  }
  const member = type.members.find((candidate) => contains(candidate, offset));
  return member === undefined || offset <= bodyStart(facts.clean, member)
    ? undefined
    : memberContext(project, { facts, type }, member);
}

type Calls = {
  readonly sites: Map<string, Context[]>;
  readonly referenced: Set<string>;
};

function addSite(calls: Calls, key: string, context: Context | undefined): void {
  const known = calls.sites.get(key);
  if (context !== undefined && known !== undefined) {
    known.push(context);
  } else if (context !== undefined) {
    calls.sites.set(key, [context]);
  }
}

/** Whether a name followed by `(` calls a method: not a keyword, and not the class after `new`. */
function isCall(clean: string, name: string, offset: number): boolean {
  return !NOT_CALLS.has(name) && !/\bnew\s+$/u.test(clean.slice(Math.max(0, offset - 8), offset));
}

function collectCalls(project: Project, facts: FileFacts, calls: Calls): void {
  const { clean } = facts;
  for (const match of clean.matchAll(CONSTRUCTION)) {
    const name = String(match[1]);
    addSite(
      calls,
      `${NEW}${name.slice(name.lastIndexOf('.') + 1)}`,
      contextAt(project, facts, match.index),
    );
  }
  for (const match of clean.matchAll(CALL)) {
    const name = String(match[1]);
    if (isCall(clean, name, match.index)) {
      addSite(calls, name, contextAt(project, facts, match.index));
    }
  }
  for (const [, owner = '', name = ''] of clean.matchAll(REFERENCE)) {
    calls.referenced.add(name === 'new' ? `${NEW}${owner}` : name);
  }
}

type Declared = { readonly counts: Map<string, number>; readonly open: Set<string> };

function declareType(declared: Declared, facts: FileFacts, type: OutlineType): void {
  const key = `${NEW}${type.name}`;
  declared.counts.set(key, (declared.counts.get(key) ?? 0) + 1);
  for (const supertype of directSupertypes(typeHeader(facts.clean, type))) {
    declared.open.add(`${NEW}${supertype.slice(supertype.lastIndexOf('.') + 1)}`);
  }
}

function declareMethod(declared: Declared, facts: FileFacts, member: Member): void {
  const key = String(member.name);
  declared.counts.set(key, (declared.counts.get(key) ?? 0) + 1);
  if (OVERRIDE.test(memberHeader(facts.clean, member))) {
    declared.open.add(key);
  }
}

/**
 * How many times each callable is declared, and the callables code the sources do not show may
 * call: a method that overrides, and the constructor of a class another class extends.
 */
function declarations(project: Project): Declared {
  const declared: Declared = { counts: new Map(), open: new Set() };
  for (const facts of project.files.values()) {
    for (const type of facts.types) {
      if (type.kind !== 'anonymous') {
        declareType(declared, facts, type);
      }
      for (const member of type.members.filter((candidate) => candidate.kind === 'method')) {
        declareMethod(declared, facts, member);
      }
    }
  }
  return declared;
}

function isStartup(context: Context | undefined, startup: ReadonlySet<string>): boolean {
  return (
    context !== undefined &&
    (context.root || (context.key !== undefined && startup.has(context.key)))
  );
}

/** The callables every call site of which is startup code, grown until nothing changes. */
function startupCallables(project: Project): Set<string> {
  const calls: Calls = { sites: new Map(), referenced: new Set() };
  for (const facts of project.files.values()) {
    collectCalls(project, facts, calls);
  }
  const { counts, open } = declarations(project);
  const eligible = [...calls.sites].filter(
    ([key]) => counts.get(key) === 1 && !open.has(key) && !calls.referenced.has(key),
  );
  const startup = new Set<string>();
  let grown = true;
  while (grown) {
    grown = false;
    for (const [key, sites] of eligible) {
      if (!startup.has(key) && sites.every((site) => isStartup(site, startup))) {
        startup.add(key);
        grown = true;
      }
    }
  }
  return startup;
}

function projectOf(index: SourceIndex): Project {
  const files = new Map<string, FileFacts>();
  const types = new Map<string, Located>();
  for (const file of index.files()) {
    const source = index.source(file);
    if (source === undefined) {
      continue;
    }
    const facts = factsOf(source.clean);
    files.set(file, facts);
    for (const type of facts.types.filter((candidate) => candidate.kind !== 'anonymous')) {
      types.set(qualifiedName(facts, type), { facts, type });
    }
  }
  return { files, types, hooks: new Map() };
}

function firstCode(clean: string, line: number): number {
  const start = offsetOfLine(clean, line);
  const found = clean.slice(start).search(/\S/u);
  return found === -1 ? start : start + found;
}

/** The calls of a collection mutator on a field of a type, by the field's name alone. */
function mutationsOf(facts: FileFacts, type: OutlineType, name: string): number[] {
  const owner = `(?:(?:this|${escapeRegExp(type.name)})\\s*\\.\\s*)?`;
  const call = `${escapeRegExp(name)}\\s*\\.\\s*(?:${MUTATORS})\\s*\\(`;
  const pattern = new RegExp(`(?<![\\w$.])${owner}${call}`, 'gu');
  return [...facts.clean.matchAll(pattern)]
    .map((match) => match.index)
    .filter((offset) => contains(type, offset));
}

export function startupFacts(index: SourceIndex): StartupFacts {
  const project = projectOf(index);
  const startup = startupCallables(project);
  function factsFor(file: string): FileFacts | undefined {
    const known = project.files.get(file);
    const source = known === undefined ? index.source(file) : undefined;
    return known ?? (source === undefined ? undefined : factsOf(source.clean));
  }
  function startupAt(facts: FileFacts, offset: number): boolean {
    return isStartup(contextAt(project, facts, offset), startup);
  }
  return {
    atStartup(file, line) {
      const facts = factsFor(file);
      return (
        facts !== undefined &&
        [firstCode(facts.clean, line), lastCode(facts.clean, line)].every((offset) =>
          startupAt(facts, offset),
        )
      );
    },
    mutatedOnlyAtStartup(file, line) {
      const facts = factsFor(file);
      const offset = facts === undefined ? 0 : firstCode(facts.clean, line);
      const type = facts?.types.filter((candidate) => contains(candidate, offset)).at(-1);
      const field = type?.members.find(
        (member) => member.kind === 'field' && contains(member, offset),
      );
      if (facts === undefined || type === undefined || field === undefined) {
        return false;
      }
      const sites = mutationsOf(facts, type, String(field.name));
      return (
        field.isStatic &&
        PRIVATE.test(memberHeader(facts.clean, field)) &&
        sites.length > 0 &&
        sites.every((site) => startupAt(facts, site))
      );
    },
  };
}
