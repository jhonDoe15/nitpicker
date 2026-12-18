import { closing, type JavaClass, type JavaSource } from '../../source-facts/java-model.mts';
import type { SourceIndex } from '../../source-facts/source-index.mts';
import { declaredIn, implemented, openBraces, opensType, withoutGenerics } from './type-text.mts';

const EXTENDS = /\bextends\s+([\w$.]+)/u;
const IMPLEMENTS = /\bimplements\b([^{]+)$/u;
const EXTENDS_LIST = /\bextends\s+([^{]+)/u;
const IMPORT = /^\s*import\s+([\w$.]+?)(\.\*)?\s*;/gmu;
const PACKAGE = /^\s*package\s+([\w$.]+)\s*;/mu;
const INTERFACE = /(?<![\w$.@])interface\s+([A-Za-z_$][\w$]*)(?:[^;{}\w$][^;{}]*)?\{/gu;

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

/** Class facts resolved the way javac does, as far as the source text shows. Anything the text cannot
 * settle answers "no", so the caller keeps reporting. */
export type ClassTable = {
  /** The classes around the offset, innermost first. */
  readonly at: (file: string, source: JavaSource, offset: number) => Located[];
  /** The innermost named class, when the offset sits directly in its body (only method, initializer
   * and lambda blocks in between) and each class around it is a member of the next. A local class,
   * or an anonymous class, enum or interface body the table does not model, gives none. */
  readonly member: (file: string, source: JavaSource, offset: number) => Located | undefined;
  readonly declarations: (found: Located, name: string) => number;
  /** Whether a project superclass, or an interface any class of the lineage implements, declares a
   * method of that name. An interface outside the sources counts as declaring any name. */
  readonly inherits: (found: Lineage, name: string) => boolean;
  /** Whether an interface the class implements declares (or, outside the sources, may declare) a
   * method of that name, such as a default method the class inherits. */
  readonly interfacesHave: (found: Located, name: string) => boolean;
  /** The superclass chain through the project sources, until it leaves them, cycles or is ambiguous. */
  readonly lineage: (start: Located) => Lineage;
  /** A written name, looked up in the enclosing classes, the single-type imports, the file's package
   * and then the wildcard imports. A class's own superclass name never resolves to the class itself:
   * `class Controller extends Controller` names another class. */
  readonly resolve: (from: Located, written: string) => Resolved;
};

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

function interfacesDeclare(tables: Tables, names: readonly string[], name: string): boolean {
  const pending = new Set(names);
  for (const simple of pending) {
    const found = interfacesNamed(tables, simple);
    if (
      found.length === 0 ||
      found.some(({ clean, open }) => declaredIn(clean, [open, closing(clean, open)], name) > 0)
    ) {
      return true;
    }
    for (const parent of found.flatMap(({ header }) => implemented(header, EXTENDS_LIST))) {
      pending.add(parent);
    }
  }
  return false;
}

function at(file: string, source: JavaSource, offset: number): Located[] {
  return located(file, source)
    .filter(({ type }) => type.start <= offset && offset <= type.end)
    .sort((left, right) => right.type.start - left.type.start);
}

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

function interfacesHave(tables: Tables, { source, type }: Located, name: string): boolean {
  return interfacesDeclare(
    tables,
    implemented(source.clean.slice(type.start, type.open), IMPLEMENTS),
    name,
  );
}

function inherits(tables: Tables, found: Lineage, name: string): boolean {
  return (
    found.classes.slice(1).some((step) => declarations(step, name) > 0) ||
    found.classes.some((step) => interfacesHave(tables, step, name))
  );
}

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

function parentOf(tables: Tables, from: Located): Resolved | undefined {
  const written = writtenParent(from);
  return written === undefined
    ? undefined
    : resolve(tables, from, { name: written, skipped: from.type });
}

function parentChain(tables: Tables, start: Located): Lineage {
  const classes = [start];
  let outside: readonly string[] = [];
  let ambiguous = false;
  for (const from of classes) {
    const parent = parentOf(tables, from);
    if (
      parent !== undefined &&
      'found' in parent &&
      !classes.some(({ type }) => type === parent.found.type)
    ) {
      classes.push(parent.found);
    } else if (parent !== undefined && 'outside' in parent) {
      outside = parent.outside;
    } else {
      ambiguous = parent !== undefined && 'ambiguous' in parent;
    }
  }
  return { classes, outside, ambiguous };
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
