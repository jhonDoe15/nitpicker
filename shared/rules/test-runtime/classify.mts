import { RULE_IDS } from '../../policy.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import { fieldOf, textOf } from '../../values/readers.mts';

type Edges = ReadonlyMap<string, readonly object[]>;
type Scope = {
  readonly edges: Edges;
  readonly isProduction: (node: string) => boolean;
};
export type TestRuntimeResult<Bridge = string> = {
  readonly test: string;
  readonly category: string;
  readonly directProductionModules: string[];
  readonly runtimeProductionModules: string[];
  readonly typeOnlyProductionModules: string[];
  readonly subprocessBridges: Bridge[];
};

function targetOf(edge: object): string {
  return textOf(fieldOf(edge, 'target'));
}

function kindOf(edge: object): unknown {
  return fieldOf(edge, 'kind');
}

export const EDGE_KINDS = Object.freeze({ RUNTIME: 'runtime', TYPE_ONLY: 'type-only' });
export const FRAMEWORK_BRIDGE = 'framework-production-runtime';
const { RUNTIME, TYPE_ONLY } = EDGE_KINDS;
const SUBPROCESS = 'subprocess-production-runtime';
const FINDING_CATEGORIES = new Set([
  RULE_IDS.noProductionRuntime,
  RULE_IDS.typeOnlyProductionDependency,
]);

function isRuntime(edge: object): boolean {
  return kindOf(edge) === RUNTIME;
}

function isTypeOnly(edge: object): boolean {
  return kindOf(edge) === TYPE_ONLY;
}

function targetsFrom(edges: Edges, node: string, follows: (edge: object) => boolean): string[] {
  return (edges.get(node) ?? []).filter(follows).map(targetOf);
}

function* reachedThrough(
  edges: Edges,
  starts: Iterable<string>,
  follows: (edge: object) => boolean,
): Generator<string, void> {
  const reached = new Set(starts);
  for (const node of reached) {
    yield node;
    for (const target of targetsFrom(edges, node, follows)) {
      reached.add(target);
    }
  }
}

function reachedByTypes(test: string, edges: Edges): Generator<string, void> {
  const plain = reachedThrough(edges, [test], (edge) => !isTypeOnly(edge));
  const crossed = [...plain].flatMap((node) => targetsFrom(edges, node, isTypeOnly));
  return reachedThrough(edges, crossed, () => true);
}

function reaches(nodes: Iterable<string>, isWanted: (node: string) => boolean): boolean {
  for (const node of nodes) {
    if (isWanted(node)) {
      return true;
    }
  }
  return false;
}

function directCategory(edges: readonly object[]): string {
  return edges.every((edge) => fieldOf(edge, 'dynamic') === true)
    ? 'dynamic-production-runtime'
    : 'direct-production-runtime';
}

export function classifyTestRuntime<Bridge = string>(
  test: string,
  {
    edges,
    isProduction,
    bridgesOf = () => [],
    bridgeCategory = SUBPROCESS,
  }: Scope & {
    readonly bridgesOf?: ((test: string, visited: Set<string>) => Bridge[]) | undefined;
    readonly bridgeCategory?: string | undefined;
  },
): TestRuntimeResult<Bridge> {
  const direct = (edges.get(test) ?? []).filter(isRuntime);
  const directProduction = direct.filter((edge) => isProduction(targetOf(edge)));
  function reachedAtRuntime(): Generator<string, void> {
    return reachedThrough(edges, direct.map(targetOf), isRuntime);
  }
  function bridges(): Bridge[] {
    return bridgesOf(test, new Set(reachedAtRuntime()));
  }
  function categoryOf(): string {
    if (directProduction.length > 0) {
      return directCategory(directProduction);
    }
    if (reaches(reachedAtRuntime(), isProduction)) {
      return 'transitive-production-runtime';
    }
    if (bridges().length > 0) {
      return bridgeCategory;
    }
    return reaches(reachedByTypes(test, edges), isProduction)
      ? RULE_IDS.typeOnlyProductionDependency
      : RULE_IDS.noProductionRuntime;
  }
  return {
    test,
    category: categoryOf(),
    directProductionModules: directProduction.map(targetOf).sort(),
    get runtimeProductionModules() {
      return [...reachedAtRuntime()].filter(isProduction).sort();
    },
    get typeOnlyProductionModules() {
      return [...reachedByTypes(test, edges)].filter(isProduction).sort();
    },
    get subprocessBridges() {
      return bridges();
    },
  };
}

function countCategories(
  results: readonly { readonly category: string }[],
): Record<string, number> {
  const counts = new Map<string, number>();
  for (const { category } of results) {
    counts.set(category, (counts.get(category) ?? 0) + 1);
  }
  return Object.fromEntries(
    [...counts.keys()].sort().map((category) => [category, present(counts.get(category))]),
  );
}

export type TestRuntimeReportShape<Result> = {
  readonly summary: {
    readonly discoveredTests: number;
    readonly analyzedTests: number;
    readonly excludedTests: number;
    readonly findings: number;
    readonly categories: Record<string, number>;
  };
  readonly exclusions: string[];
  readonly tests: Result[];
  readonly findings: Result[];
};

export function testRuntimeReport<Result extends { readonly category: string }>({
  tests,
  excluded = [],
  classify,
}: {
  readonly tests: readonly string[];
  readonly excluded?: readonly string[] | undefined;
  readonly classify: (test: string) => Result;
}): TestRuntimeReportShape<Result> {
  const results = tests.map(classify);
  const findings = results.filter(({ category }) => FINDING_CATEGORIES.has(category));
  return {
    summary: {
      discoveredTests: tests.length + excluded.length,
      analyzedTests: results.length,
      excludedTests: excluded.length,
      findings: findings.length,
      categories: countCategories(results),
    },
    exclusions: [...excluded],
    tests: results,
    findings,
  };
}
