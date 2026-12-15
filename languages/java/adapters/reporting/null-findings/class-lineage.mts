// Resolves class names the way javac does, as far as the source text shows: a written name is looked up
// in the enclosing classes, the single-type imports, the file's package and then the wildcard imports, and
// each class's superclass chain is followed through the project sources. ending-calls.mts uses it to know
// which class a call names, whether the call sits directly in a named class body, and whether a supertype
// declares a method of the same name; anything the text cannot settle answers "no", so the caller keeps
// reporting.
import { closing, type JavaClass, type JavaSource } from '../source-facts/java-model.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';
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
  readonly lineage: (start: Located) => Lineage;
  readonly resolve: (from: Located, written: string, skipped?: JavaClass) => Resolved;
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

export function classTable(index: SourceIndex): ClassTable {
  let table: Map<string, Located[]> | undefined;
  let interfaces: Map<string, { clean: string; open: number; header: string }[]> | undefined;
  const lineages = new Map<JavaClass, Lineage>();

  function byName(): Map<string, Located[]> {
    if (table === undefined) {
      table = new Map();
      for (const file of index.files()) {
        const source = index.source(file);
        for (const found of source === undefined ? [] : located(file, source)) {
          table.set(found.name, [...(table.get(found.name) ?? []), found]);
        }
      }
    }
    return table;
  }

  /** Project interfaces by simple name; a name declared twice keeps both, so either may count. */
  function interfacesNamed(name: string): { clean: string; open: number; header: string }[] {
    if (interfaces === undefined) {
      interfaces = new Map();
      for (const file of index.files()) {
        const clean = index.source(file)?.clean ?? '';
        for (const match of clean.matchAll(INTERFACE)) {
          const found = { clean, open: match.index + match[0].length - 1, header: match[0] };
          const simple = String(match[1]);
          interfaces.set(simple, [...(interfaces.get(simple) ?? []), found]);
        }
      }
    }
    return interfaces.get(name) ?? [];
  }

  // An interface outside the sources may declare any name, so it counts as declaring it.
  function interfaceDeclares(simple: string, name: string, seen: Set<string>): boolean {
    seen.add(simple);
    const found = interfacesNamed(simple);
    return (
      found.length === 0 ||
      found.some(
        ({ clean, open, header }) =>
          declaredIn(clean, [open, closing(clean, open)], name) > 0 ||
          implemented(header, EXTENDS_LIST).some(
            (parent) => !seen.has(parent) && interfaceDeclares(parent, name, seen),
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
        openBraces(source.clean, (chain[place + 1]?.type.open ?? -1) + 1, step.type.start)
          .length === 0,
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

  /** Whether a project superclass, or an interface any class of the lineage implements, declares (or,
   * for an interface outside the sources, may declare) a method of that name. */
  function inherits(found: Lineage, name: string): boolean {
    const seen = new Set<string>();
    return (
      found.classes.slice(1).some((step) => declarations(step, name) > 0) ||
      found.classes.some(({ source, type }) =>
        implemented(source.clean.slice(type.start, type.open), IMPLEMENTS).some(
          (simple) => !seen.has(simple) && interfaceDeclares(simple, name, seen),
        ),
      )
    );
  }

  // `skipped` is the class whose own superclass is being resolved: `class Controller extends Controller`
  // names another class.
  function resolve(from: Located, written: string, skipped?: JavaClass): Resolved {
    const { nested, exact, local, wildcards } = candidates(from, written);
    const tiers = [
      ...nested.map((name) => [name]),
      ...(exact === undefined ? [[local], wildcards, [written]] : [[exact]]),
    ];
    for (const tier of tiers) {
      const found = tier
        .flatMap((name) => byName().get(name) ?? [])
        .filter(({ type }) => type !== skipped);
      if (found.length > 1) {
        return { ambiguous: true };
      }
      if (found[0] !== undefined) {
        return { found: found[0] };
      }
    }
    return { outside: exact === undefined ? [local, ...wildcards, written] : [exact] };
  }

  function lineage(start: Located): Lineage {
    const memo = lineages.get(start.type);
    if (memo !== undefined) {
      return memo;
    }
    const classes = [start];
    let result: Lineage = { classes, outside: [], ambiguous: false };
    lineages.set(start.type, result);
    for (let written = writtenParent(start), from = start; written !== undefined;) {
      const parent = resolve(from, written, from.type);
      if ('ambiguous' in parent) {
        result = { classes, outside: [], ambiguous: true };
        break;
      }
      if ('outside' in parent || classes.some(({ type }) => type === parent.found.type)) {
        result = { classes, outside: 'outside' in parent ? parent.outside : [], ambiguous: false };
        break;
      }
      classes.push(parent.found);
      from = parent.found;
      written = writtenParent(from);
    }
    lineages.set(start.type, result);
    return result;
  }

  return { at, member, declarations, inherits, lineage, resolve };
}
