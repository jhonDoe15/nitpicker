// Resolves class names the way javac does, as far as the source text shows: a written name is looked up
// in the enclosing classes, the single-type imports, the file's package and then the wildcard imports, and
// each class's superclass chain is followed through the project sources. ending-calls.mts uses it to know
// which method an unqualified or class-qualified call reaches; a name that stays ambiguous resolves to
// nothing, so the caller keeps reporting.
import type { JavaClass, JavaSource } from '../source-facts/java-model.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';

const EXTENDS = /\bextends\s+([\w$.]+)/u;
const IMPORT = /^\s*import\s+([\w$.]+?)(\.\*)?\s*;/gmu;
const PACKAGE = /^\s*package\s+([\w$.]+)\s*;/mu;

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
type Resolved =
  | { readonly found: Located }
  | { readonly outside: readonly string[] }
  | { readonly ambiguous: true };

export type ClassTable = {
  readonly all: () => readonly Located[];
  readonly at: (file: string, source: JavaSource, offset: number) => Located[];
  readonly lineage: (start: Located) => Lineage;
  readonly resolve: (from: Located, written: string, skipped?: JavaClass) => Resolved;
};

function withoutGenerics(text: string): string {
  let depth = 0;
  let kept = '';
  for (const character of text) {
    depth += character === '<' ? 1 : 0;
    kept += depth === 0 ? character : ' ';
    depth -= character === '>' ? 1 : 0;
  }
  return kept;
}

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

  function all(): Located[] {
    return [...byName().values()].flat();
  }

  function at(file: string, source: JavaSource, offset: number): Located[] {
    return located(file, source)
      .filter(({ type }) => type.start <= offset && offset <= type.end)
      .sort((left, right) => right.type.start - left.type.start);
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

  return { all, at, lineage, resolve };
}
