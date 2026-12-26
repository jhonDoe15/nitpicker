export type Shaped = {
  readonly className: string;
  readonly simpleName: string;
  readonly source: { readonly imports: readonly string[]; readonly serialVersioned: boolean };
  readonly type: { readonly supertypes: readonly string[] };
};

function names(text: string): ReadonlySet<string> {
  return new Set(text.split(' '));
}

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
const MANAGEMENT = /MX?Bean$/u;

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
  function ownTypes(supertype: string, { source }: Declaration): readonly Declaration[] {
    const imported = source.imports.find((name) => name.endsWith(`.${supertype}`));
    const own = imported === undefined || ownNames.has(imported) ? bySimple.get(supertype) : [];
    return own ?? [];
  }
  const links = declarations.flatMap((declaration) =>
    declaration.type.supertypes.map((supertype) => ({
      declaration,
      supertype,
      parents: ownTypes(supertype, declaration),
    })),
  );
  const found = new Set(
    links
      .filter(
        ({ declaration, supertype, parents }) =>
          parents.length === 0 && starts(supertype, declaration),
      )
      .map(({ declaration }) => declaration.className),
  );
  const heirs = Map.groupBy(
    links.flatMap(({ declaration, parents }) =>
      parents.map((parent) => ({ parent: parent.className, heir: declaration.className })),
    ),
    ({ parent }) => parent,
  );
  for (const name of found) {
    for (const { heir } of heirs.get(name) ?? []) {
      found.add(heir);
    }
  }
  return found;
}

export function libraryShaped(
  declarations: readonly Shaped[],
  isKnown: (imported: string) => boolean,
): Set<string> {
  return spread(
    declarations,
    (supertype, { source: { imports } }) =>
      isLibrary(supertype, imports) &&
      !imports.some((name) => name.endsWith(`.${supertype}`) && isKnown(name)),
  );
}

export function frameworkShaped(declarations: readonly Shaped[]): Set<string> {
  const foreign = libraryShaped(declarations, () => false);
  const serialized = spread(declarations, (supertype) => SERIALIZED.has(supertype));
  const unversioned = declarations.filter(
    ({ className, source }) => serialized.has(className) && !source.serialVersioned,
  );
  const managed = declarations.filter(({ simpleName }) => MANAGEMENT.test(simpleName));
  return new Set([...foreign, ...[...unversioned, ...managed].map(({ className }) => className)]);
}
