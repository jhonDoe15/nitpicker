// Resolves class names the way javac does, as far as the source text shows: a written name is looked up
// in the enclosing classes, the single-type imports, the file's package and then the wildcard imports, and
// each class's superclass chain is followed through the project sources. ending-calls.mts uses it to know
// which class a call names, whether the call sits directly in a named class body, and whether a supertype
// declares a method of the same name; anything the text cannot settle answers "no", so the caller keeps
// reporting.
import { closing, type JavaClass, type JavaSource } from '../../source-facts/java-model.mts';
import type { SourceIndex } from '../../source-facts/source-index.mts';
import { declaredIn, implemented, openBraces, opensType, withoutGenerics } from './type-text.mts';

const EXTENDS = /\bextends\s+([\w$.]+)/u;
const IMPLEMENTS = /\bimplements\s+([^{]+)$/u;
const EXTENDS_LIST = /\bextends\s+([^{]+)/u;
const IMPORT = /^\s*import\s+([\w$.]+?)(\.\*)?\s*;/gmu;
const PACKAGE = /^\s*package\s+([\w$.]+)\s*;/mu;
const INTERFACE = /(?<![\w$.@])interface\s+([A-Za-z_$][\w$]*)[^;{}]*\{/gu;

export type Located = {
  readonly file: string;
  readonly source: JavaSource;
  readonly type: JavaClass;
  /** The canonical name, nested classes joined with `.`. */
  readonly name: string;
};
/** A class, its project superclasses, the full names its first class outside the sources may have, and
 * whether a superclass name could not be told apart. */
export type Lineage = {
  readonly classes: readonly Located[];
  readonly outside: readonly string[];
  readonly ambiguous: boolean;
};
/** What a written class name stands for: a project class, or the names of a class outside the sources. */
export type Resolved =
  | { readonly found: Located }
  | { readonly outside: readonly string[] }
  | { readonly ambiguous: true };

export type ClassTable = {
  readonly at: (file: string, source: JavaSource, offset: number) => Located[];
  readonly member: (file: string, source: JavaSource, offset: number) => Located | undefined;
  readonly declarations: (found: Located, name: string) => number;
  readonly inherits: (found: Lineage, name: string) => boolean;
  readonly interfacesHave: (found: Located, name: string) => boolean;
  readonly lineage: (start: Located) => Lineage;
  readonly resolve: (from: Located, written: string) => Resolved;
};

/** The superclass name written in a class header; a bound such as `<T extends Model>` is not one. */
function writtenParent(found: Located): string | undefined {
  const header = found.source.clean.slice(found.type.start, found.type.open);
  return EXTENDS.exec(withoutGenerics(header))?.[1];
}

function enclosing(source: JavaSource, type: JavaClass): JavaClass[] {
  return source.classes
    .filter((outer) => outer.start < type.start && type.end <= outer.end)
    .sort((left, right) => left.start - right.start);
}

function located(file: string, source: JavaSource): Located[] {
  const local = PACKAGE.exec(source.clean)?.[1];
  return source.classes.map((type) => ({
    file,
    source,
    type,
    name: [local, ...enclosing(source, type).map((outer) => outer.name), type.name]
      .filter((part) => part !== undefined)
      .join('.'),
  }));
}

type Candidates = {
  readonly nested: readonly string[];
  readonly exact: string | undefined;
  readonly local: string;
  readonly wildcards: readonly string[];
};

/** The full names a written name may have: nested in an enclosing class, a single-type import, the
 * file's package, a wildcard import, or the name as written. */
function candidates(from: Located, written: string): Candidates {
  const [first = '', ...rest] = written.split('.');
  const tail = rest.map((part) => `.${part}`).join('');
  const imports = [...from.source.clean.matchAll(IMPORT)];
  const exact = imports.find((match) => !match[2] && match[1]?.split('.').at(-1) === first)?.[1];
  const local = PACKAGE.exec(from.source.clean)?.[1];
  const outer = [from.type, ...enclosing(from.source, from.type)];
  return {
    nested: located(from.file, from.source)
      .filter(({ type }) => outer.includes(type))
      .sort((left, right) => right.type.start - left.type.start)
      .map(({ name }) => `${name}.${written}`),
    exact: exact === undefined ? undefined : `${exact}${tail}`,
    local: local === undefined ? written : `${local}.${written}`,
    wildcards: imports.filter((match) => match[2]).map((match) => `${String(match[1])}.${written}`),
  };
}

type Declared = { readonly clean: string; readonly open: number; readonly header: string };

/** The per-table facts, each built the first time it is asked for. */
type Tables = {
  readonly index: SourceIndex;
  readonly built: { classes?: Map<string, Located[]>; interfaces?: Map<string, Declared[]> };
  readonly lineages: Map<JavaClass, Lineage>;
};

function classesNamed({ index, built }: Tables): Map<string, Located[]> {
  built.classes ??= Map.groupBy(
    index.files().flatMap((file) => {
      const source = index.source(file);
      return source === undefined ? [] : located(file, source);
    }),
    (found) => found.name,
  );
  return built.classes;
}

/** Project interfaces by simple name; a name declared twice keeps both, so either may count. */
function interfacesNamed({ index, built }: Tables, name: string): Declared[] {
  built.interfaces ??= Map.groupBy(
    index.files().flatMap((file) => {
      const clean = index.source(file)?.clean ?? '';
      return [...clean.matchAll(INTERFACE)].map((match) => ({
        simple: String(match[1]),
        clean,
        open: match.index + match[0].length - 1,
        header: match[0],
      }));
    }),
    (found) => found.simple,
  );
  return built.interfaces.get(name) ?? [];
}

// An interface outside the sources may declare any name, so it counts as declaring it.
function interfaceDeclares(
  tables: Tables,
  simple: string,
  wanted: { readonly name: string; readonly seen: Set<string> },
): boolean {
  wanted.seen.add(simple);
  const found = interfacesNamed(tables, simple);
  return (
    found.length === 0 ||
    found.some(
      ({ clean, open, header }) =>
        declaredIn(clean, [open, closing(clean, open)], wanted.name) > 0 ||
        implemented(header, EXTENDS_LIST).some(
          (parent) => !wanted.seen.has(parent) && interfaceDeclares(tables, parent, wanted),
        ),
    )
  );
}

function at(file: string, source: JavaSource, offset: number): Located[] {
  return located(file, source)
    .filter(({ type }) => type.start <= offset && offset <= type.end)
    .sort((left, right) => right.type.start - left.type.start);
}

// The innermost named class, when the offset sits directly in its body (only method, initializer and
// lambda blocks in between) and each class around it is a member of the next: a local class, or an
// anonymous class, enum or interface body the table does not model, gives none.
function member(file: string, source: JavaSource, offset: number): Located | undefined {
  const chain = at(file, source, offset);
  const members = chain.every(
    (step, place) =>
      openBraces(source.clean, (chain[place + 1]?.type.open ?? -1) + 1, step.type.start).length ===
      0,
  );
  const inner = chain[0];
  return inner !== undefined &&
    members &&
    !openBraces(source.clean, inner.type.open + 1, offset).some((brace) =>
      opensType(source.clean, brace),
    )
    ? inner
    : undefined;
}

function declarations(found: Located, name: string): number {
  return declaredIn(found.source.clean, [found.type.open, found.type.end], name);
}

/** Whether an interface the class implements declares (or, outside the sources, may declare) a
 * method of that name, such as a default method the class inherits. */
function interfacesHave(tables: Tables, { source, type }: Located, name: string): boolean {
  const wanted = { name, seen: new Set<string>() };
  return implemented(source.clean.slice(type.start, type.open), IMPLEMENTS).some(
    (simple) => !wanted.seen.has(simple) && interfaceDeclares(tables, simple, wanted),
  );
}

/** Whether a project superclass, or an interface any class of the lineage implements, declares (or,
 * for an interface outside the sources, may declare) a method of that name. */
function inherits(tables: Tables, found: Lineage, name: string): boolean {
  return (
    found.classes.slice(1).some((step) => declarations(step, name) > 0) ||
    found.classes.some((step) => interfacesHave(tables, step, name))
  );
}

// `skipped` is the class whose own superclass is being resolved: `class Controller extends Controller`
// names another class.
function resolve(
  tables: Tables,
  from: Located,
  written: { readonly name: string; readonly skipped?: JavaClass },
): Resolved {
  const { nested, exact, local, wildcards } = candidates(from, written.name);
  const tiers = [
    ...nested.map((name) => [name]),
    ...(exact === undefined ? [[local], wildcards, [written.name]] : [[exact]]),
  ];
  for (const tier of tiers) {
    const found = tier
      .flatMap((name) => classesNamed(tables).get(name) ?? [])
      .filter(({ type }) => type !== written.skipped);
    if (found.length > 1) {
      return { ambiguous: true };
    }
    if (found[0] !== undefined) {
      return { found: found[0] };
    }
  }
  return { outside: exact === undefined ? [local, ...wildcards, written.name] : [exact] };
}

/** Follows the superclass chain from `start` until it leaves the sources, cycles or is ambiguous. */
function parentChain(tables: Tables, start: Located): Lineage {
  const classes = [start];
  for (let written = writtenParent(start), from = start; written !== undefined;) {
    const parent = resolve(tables, from, { name: written, skipped: from.type });
    if ('ambiguous' in parent) {
      return { classes, outside: [], ambiguous: true };
    }
    if ('outside' in parent || classes.some(({ type }) => type === parent.found.type)) {
      return { classes, outside: 'outside' in parent ? parent.outside : [], ambiguous: false };
    }
    classes.push(parent.found);
    from = parent.found;
    written = writtenParent(from);
  }
  return { classes, outside: [], ambiguous: false };
}

function lineage(tables: Tables, start: Located): Lineage {
  const known = tables.lineages.get(start.type);
  if (known !== undefined) {
    return known;
  }
  const result = parentChain(tables, start);
  tables.lineages.set(start.type, result);
  return result;
}

export function classTable(index: SourceIndex): ClassTable {
  const tables: Tables = { index, built: {}, lineages: new Map() };
  return {
    at,
    member,
    declarations,
    inherits: (found, name) => inherits(tables, found, name),
    interfacesHave: (found, name) => interfacesHave(tables, found, name),
    lineage: (start) => lineage(tables, start),
    resolve: (from, written) => resolve(tables, from, { name: written }),
  };
}
