import { DUPLICATE_CLASS_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { EXCEPTION_HINT, allowedForm } from '../../../../../shared/policy.mts';
import { outerClass } from '../../../ingest/class-names.mts';
import { declarationsByEngine, readDeclarations } from '../source-declarations.mts';
import type { ReadProject } from '../test-only/test-only-classes.mts';
import { classFinding, type ClassFinding } from '../whole-build/class-finding.mts';

type Module = Omit<ReadProject, 'classes'> & { readonly classes: ReadonlySet<string> };
type Pair = {
  readonly className: string;
  readonly runner: Module;
  readonly copies: readonly [Module, Module];
};
type Declared = { readonly file: string; readonly line: number } | undefined;
type Placed = Pair & { readonly at: NonNullable<Declared>; readonly other: Module };

const MESSAGE = `Class {name} is also declared in {other}, and the runtime class path of {runner} holds both modules. Only one copy is loaded. ${allowedForm('Keep one copy and let the other module depend on it.')} ${EXCEPTION_HINT}`;

function pairOn(runner: Module, modules: ReadonlyMap<string, Module>, className: string): Pair[] {
  const running = (runner.runtimeModules ?? []).map((qualifier) => modules.get(qualifier));
  const [kept, ignored] = [runner, ...running].filter(
    (module) => module?.classes.has(className) === true,
  );
  return kept === undefined || ignored === undefined
    ? []
    : [{ className, runner, copies: [kept, ignored] }];
}

function pairsIn(modules: readonly Module[]): Pair[] {
  const byQualifier = new Map(modules.map((module) => [module.qualifier, module]));
  const owners = Map.groupBy(
    modules.flatMap(({ classes }) => [...classes]),
    (className) => className,
  );
  return [...owners]
    .filter(([, found]) => found.length > 1)
    .flatMap(([className]) =>
      modules.flatMap((runner) => pairOn(runner, byQualifier, className)).slice(0, 1),
    );
}

function nameOf({ qualifier }: Module): string {
  return qualifier === '' ? 'the root module' : qualifier;
}

function placed(pair: Pair, sourceIn: (module: Module, name: string) => Declared): Placed[] {
  const [kept, ignored] = pair.copies;
  const removable = kept === pair.runner ? [kept, ignored] : [ignored, kept];
  const sources = removable.map((module) => sourceIn(module, pair.className));
  if (sources[0]?.file === sources[1]?.file) {
    return [];
  }
  return removable
    .flatMap((module, index) => {
      const at = sources[index];
      return at === undefined ? [] : [{ ...pair, at, other: module === kept ? ignored : kept }];
    })
    .slice(0, 1);
}

function finding({ className, runner, at, other }: Placed): ClassFinding {
  return classFinding(
    { className, ...at },
    {
      rule: DUPLICATE_CLASS_RULE,
      message: MESSAGE,
      values: { other: nameOf(other), runner: nameOf(runner) },
    },
  );
}

function rootsOf({ sourceRoots, kotlinSourceRoots }: Module): string[] {
  return [...sourceRoots, ...kotlinSourceRoots];
}

export function readDuplicateClassFindings(
  projectRoot: string,
  projects: readonly ReadProject[],
): ClassFinding[] {
  const pairs = pairsIn(
    projects.map((project) => ({ ...project, classes: new Set(project.classes.map(outerClass)) })),
  );
  const modules = [...new Set(pairs.flatMap(({ copies }) => copies))];
  const answered = declarationsByEngine(projectRoot, modules.flatMap(rootsOf));
  const declared = new Map(
    modules.map((module) => [module, readDeclarations(projectRoot, rootsOf(module), answered)]),
  );
  return pairs
    .flatMap((pair) => placed(pair, (module, name) => declared.get(module)?.get(name)))
    .map(finding)
    .toSorted((left, right) => left.path.localeCompare(right.path));
}
