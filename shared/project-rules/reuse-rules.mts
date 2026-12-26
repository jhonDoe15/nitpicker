import type { CouplingColumns, LanguageColumns, RuleEntry } from './typed/rule-types.mts';

const STRUCTURE_TOOL = 'structure';

type FeatureIds = {
  readonly sharedUsedByOneFeature: string;
  readonly featureInternalImport: string;
  readonly sharedImportsFeature: string;
  readonly featureCycle: string;
  readonly foreignFeaturePersistence: string;
};

type ReuseIds = FeatureIds & {
  readonly duplicateDefinition: string;
  readonly siblingCopyEdit: string;
  readonly nearDuplicate: string;
  readonly exportedNameCollision: string;
  readonly redefinedLibraryComponent: string;
  readonly newIconAsset: string;
};

const COUPLING = 'coupling';
const QUALIFIED_NAMES =
  "Go code names another package's export through the package (`billing.Total`, `report.Total`), so two exports with one name never meet unqualified, and two dot imports that both define a name do not compile";
const GO_NO_IMPORT_CYCLES =
  'the Go compiler rejects an import cycle between packages, so a cycle never builds and there is nothing for the rule to report';
const NO_REEXPORT =
  'the language has no re-exports: a class has one importable name, in the package that declares it, so there is no public path to the same class to go around (a facade is a different class)';

export function entryPointRule(
  ids: { readonly publicAlternativeBypass: string },
  enforcedBy: LanguageColumns,
): RuleEntry {
  return {
    id: ids.publicAlternativeBypass,
    check: 'entry-points',
    limit:
      "none: importing around a public entry point fails, an import from inside a folder of a name the folder's entry point re-exports, from outside the folder and not from a composition root (TypeScript: the `index.ts` of a top-level source folder; Python: the `__init__.py` of a top-level package, or of each subpackage when there is one top-level package, that lists the name in `__all__`; Kotlin, for Kotlin code: a public `typealias` of a class in a subpackage; Go: an exported type alias, `type Order = orders.Order`, of a type in a subpackage, imported around from outside the alias's folder and not from package `main`)",
    enforcedBy,
    notApplicable: { java: NO_REEXPORT },
  };
}

function featureFolderRules(ids: FeatureIds): RuleEntry[] {
  return [
    {
      id: ids.sharedUsedByOneFeature,
      check: COUPLING,
      limit:
        'a module under a shared root (`layout.sharedRoots`) that exactly one feature reaches and nothing else uses',
    },
    {
      id: ids.featureInternalImport,
      check: COUPLING,
      limit:
        'a production module outside a feature (`layout.featureRoots`) that imports a module behind its public face (Python: other than `__init__.py` and the modules directly in the feature folder not named `_*`; Java and Kotlin: a class in a sub-package of the feature package, from compiled class dependencies, left to ArchUnit `spring-feature-boundary` in a Spring app without `layout.featureRoots`; Rust: a module two or more levels under the feature, from `use` and written paths); TypeScript and JavaScript: dependency-cruiser `feature-internals-only-through-index`, `features-do-not-import-other-feature-internals`',
    },
    {
      id: ids.sharedImportsFeature,
      check: COUPLING,
      limit:
        'a production module under a shared root (`layout.sharedRoots`) that imports a feature module; Java and Kotlin in a Spring app without `layout.featureRoots`: ArchUnit `spring-shared-pure`; TypeScript and JavaScript: dependency-cruiser `shared-does-not-import-features`',
    },
    {
      id: ids.featureCycle,
      check: COUPLING,
      limit:
        'a runtime import between two features that closes a cycle of features (imports only for the type checker do not count; Java and Kotlin: compiled class dependencies, and a Spring app without `layout.featureRoots` has its root sub-packages as features); TypeScript and JavaScript: dependency-cruiser `no-production-cycles`, which reports every module cycle',
    },
    {
      id: ids.foreignFeaturePersistence,
      check: COUPLING,
      limit:
        "a production module of one feature that uses a persistent entity or data access module of another feature, also through that feature's public face (re-exports are followed by name); TypeScript and JavaScript: a module importing a database client or ORM, or defining TypeORM, MikroORM, Sequelize, Mongoose or Drizzle tables, reported by the `structure` check; Python: a module importing a database driver or ORM session API, or defining Django, SQLAlchemy, SQLModel (`table=True`), Peewee, Tortoise or document models; Java and Kotlin: `@Entity`, `@MappedSuperclass`, Spring Data `@Document`, `@Table`, `@RedisHash`, `@Node`, Exposed tables and entities, `@Repository`, Spring Data repository interfaces, or a class using JDBC, JPA `EntityManager`, Hibernate sessions, Spring JDBC, R2DBC or Mongo templates, jOOQ or Jdbi; read models (`@Immutable`, `@Subselect`, `@View`, TypeORM `@ViewEntity`) are not persistence",
    },
  ];
}

export function reuseRules(ids: ReuseIds, reactEnforcedBy: LanguageColumns): RuleEntry[] {
  return [
    ...featureFolderRules(ids),
    {
      id: ids.duplicateDefinition,
      check: STRUCTURE_TOOL,
      limit:
        'a used literal `const`, function or `type` with one name and text in two modules of a package (Java and Kotlin: a source file is a module, a static, `object` or top-level function a function; Go: top-level functions outside build-constrained files, a `.go` file is a module and the packages of a Go module are one package). A package-private Java `static` number or a Kotlin `internal const val` of at most 10,000 is not compared',
    },
    {
      id: ids.siblingCopyEdit,
      check: STRUCTURE_TOOL,
      limit:
        'a function or class edited so that it drifts from its same-named copy in another module of the package, at least 80% the same tokens before and after, while that copy is left unedited (Java and Kotlin: top-level classes and static, `object` and top-level functions; Go: top-level functions outside build-constrained files, across the packages of a Go module)',
    },
    {
      id: ids.nearDuplicate,
      check: STRUCTURE_TOOL,
      limit:
        'two production functions whose syntax trees are proved copies: the same apart from renamed locals, or apart from at most 4 values, literals or types, or sharing a run of at least 3 statements (30 tree nodes) that leaves at most one value for the code after it; or the same logic written another way: a loop and the `any`/`all`/stream call that replaces it, a call to a same-file helper that cannot be overridden and the body of that helper, or guards and local values that a solver (Z3, fixed resource limit) proves equal for every input (arithmetic is an opaque value: integers overflow and floats round); both need at least 30 shared tree nodes, 80% of each function. Functions that one function with at most 4 parameters can replace are one finding, at the copy that sorts last, which names every other one; functions that share only a run are one finding for that run, which names each with its lines. Copies that differ only in names and string or number literals, both large enough for `duplicate-clone` (5 lines, and 100 tokens, or 50 when only the function name differs), are left to it; Rust has no `duplicate-clone`, so they are reported. Rust names are compared by the item they stand for: functions that use one name for different items (equal runs in them still count), queries on different tables or columns of a `table!` module, conversions between different types, functions that only forward their arguments or copy fields, and code in `examples/`, `build.rs` and generated files are left out. Java, Kotlin and Go copies that differ only in primitive, boxed, number or generic types (`int`/`long`, `Integer`, `float32`/`float64`, `Object`, `any`, `T`), the helpers named after those types and sizes, in one file or in sibling files named after the types (`Ints`, `Longs`), are a type-specialized family and are left out, and so are the platform variants of one Kotlin Multiplatform declaration in different `src/<platform>Main/` source sets, and a Go file with a build constraint (a `//go:build` line or a `_linux.go` suffix) is not compared with another file. On Java and Kotlin, `equals`, `hashCode` and `toString` of two classes that differ only in class and field names are left out, and so are `equals` and `hashCode` that only compare or combine fields. Modules that differ only in the version of a folder (`spark/v3.5`, `spark/v4.1`) are one finding for all versions, and copies inside them are reported once, in the newest version that has them. Two example or benchmark programs, two test files among the main sources of a test module, and translations of the same texts are not compared. Neither are two functions that only pass their values on to one call or a chain of fewer than 6, constructors of two classes that only fill their fields, or overloads of one Java or Kotlin method that only pass on the parameter whose type differs',
    },
    {
      id: ids.exportedNameCollision,
      check: STRUCTURE_TOOL,
      limit:
        'two different exports with one name that a module imports both of, keeping the name for one (Java: one imported, the other written fully qualified; Java and Kotlin functions overload, so they are left out)',
      notApplicable: { go: QUALIFIED_NAMES },
    },
    {
      id: ids.redefinedLibraryComponent,
      check: STRUCTURE_TOOL,
      limit: 'React only: a component named like one the project renders from a dependency',
      enforcedBy: reactEnforcedBy,
    },
    {
      id: ids.newIconAsset,
      check: STRUCTURE_TOOL,
      limit: 'React only: a new icon-sized `.svg` file while an icon package is a dependency',
      enforcedBy: reactEnforcedBy,
    },
  ];
}

export function couplingRules(
  ids: { readonly stabilityDirection: string; readonly packageCycle: string },
  { everyLanguage, withoutGo }: CouplingColumns,
): RuleEntry[] {
  return [
    {
      id: ids.stabilityDirection,
      check: COUPLING,
      limit:
        'a package depending on a less stable package; a feature folder is one unit, and edges between its public face and its own internals do not count; an import that exists only for the type checker (`import type`, `if TYPE_CHECKING:`) is never the reported dependency, but still counts toward instability',
      enforcedBy: everyLanguage,
    },
    {
      id: ids.packageCycle,
      check: COUPLING,
      limit:
        'packages that depend on each other in a loop, one finding per package (Java and Kotlin: compiled class dependencies, so mixed Java and Kotlin edges count; TypeScript and JavaScript: the folders of the production modules, from their runtime imports, so a type-only import is not an edge, and neither is an import between a folder and its own subfolder; Rust, report-only: the modules directly under the crate root, each with its folder, and below them the modules of one parent that have modules of their own, from `use` and written paths, so neither a module and its own child nor two files of one module make a cycle); a cycle that a reported `feature-cycle` fully explains (its packages lie in two or more features of that cycle, and removing the edges of that feature cycle leaves no cycle) is left to that rule (TypeScript and JavaScript have no `feature-cycle`: a cycle between folders of two or more features is left out only when removing the imports that are part of a cycle between files, or that come from stories, mocks and fixtures, leaves no cycle)',
      enforcedBy: withoutGo,
      notApplicable: { go: GO_NO_IMPORT_CYCLES },
    },
  ];
}
