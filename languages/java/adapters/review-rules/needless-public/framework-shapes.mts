export type Shaped = {
  readonly className: string;
  readonly simpleName: string;
  readonly source: { readonly imports: readonly string[]; readonly serialVersioned: boolean };
  readonly type: { readonly supertypes: readonly string[] };
};

const names = (text: string): ReadonlySet<string> => new Set(text.split(' '));
const LANG = names(
  'Object Record Enum Throwable Exception RuntimeException Error IllegalArgumentException ' +
    'IllegalStateException Comparable Runnable Iterable AutoCloseable Cloneable',
);
const IMPORTED = names(
  'Comparator Callable Supplier Function BiFunction Consumer BiConsumer Predicate Iterator ' +
    'Closeable Serializable',
);
const SERIALIZED = names(
  'Serializable Throwable Exception RuntimeException Error IllegalArgumentException ' +
    'IllegalStateException',
);
const JDK_PACKAGE = /^javax?(?:\.|$)/u;
const MANAGEMENT = /M[X]?Bean$/u;

function isLibrary(supertype: string, imports: readonly string[]): boolean {
  const imported = imports.find((name) => name.endsWith(`.${supertype}`));
  if (imported !== undefined) {
    return !(JDK_PACKAGE.test(imported) && (LANG.has(supertype) || IMPORTED.has(supertype)));
  }
  const fromWildcard = IMPORTED.has(supertype) && imports.every((name) => JDK_PACKAGE.test(name));
  return !(LANG.has(supertype) || fromWildcard);
}

function spread<Declaration extends Shaped>(
  declarations: readonly Declaration[],
  starts: (supertype: string, declaration: Declaration) => boolean,
): Set<string> {
  const bySimple = Map.groupBy(declarations, ({ simpleName }) => simpleName);
  const ownNames = new Set(declarations.map(({ className }) => className));
  const found = new Set<string>();
  function reaches(supertype: string, declaration: Declaration): boolean {
    const { imports } = declaration.source;
    const imported = imports.find((name) => name.endsWith(`.${supertype}`));
    const own = imported === undefined || ownNames.has(imported) ? bySimple.get(supertype) : [];
    return own === undefined || own.length === 0
      ? starts(supertype, declaration)
      : own.some(({ className }) => found.has(className));
  }
  let size = -1;
  while (size < found.size) {
    size = found.size;
    for (const declaration of declarations) {
      if (declaration.type.supertypes.some((name) => reaches(name, declaration))) {
        found.add(declaration.className);
      }
    }
  }
  return found;
}

export function frameworkShaped(declarations: readonly Shaped[]): Set<string> {
  const foreign = spread(declarations, (supertype, { source }) =>
    isLibrary(supertype, source.imports),
  );
  const serialized = spread(declarations, (supertype) => SERIALIZED.has(supertype));
  const unversioned = declarations.filter(
    ({ className, source }) => serialized.has(className) && !source.serialVersioned,
  );
  const managed = declarations.filter(({ simpleName }) => MANAGEMENT.test(simpleName));
  return new Set([...foreign, ...[...unversioned, ...managed].map(({ className }) => className)]);
}
