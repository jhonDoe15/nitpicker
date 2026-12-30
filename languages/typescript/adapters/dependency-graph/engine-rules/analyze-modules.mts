import { addToGroup } from '../../../../../shared/lists/lists.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import { type GraphIndex, graphIndex } from './graph-index.mts';
import { deriveReachables } from './reachables.mts';
import {
  type Fields,
  type Patterns,
  type Rule,
  ownsKey,
  patternCache,
} from './matchers/rule-patterns.mts';
import {
  type RuleSet,
  dependencyValidation,
  rulesByUse,
  rulesOf,
  validateModule,
} from './matchers/validations.mts';

type Options = Readonly<Record<string, unknown>> & { readonly ruleSet?: RuleSet };

export type AnalyzeModules = (modules: Fields[], options: Options) => unknown;

type Environment = Readonly<Record<string, string | undefined>>;

const DERIVED_ON_INPUT = ['instability', 'reaches', 'reachable'];

function isObject(value: unknown): value is Fields {
  return typeof value === 'object' && value !== null;
}

function hasRule(ruleSet: RuleSet | undefined, test: (rule: Rule) => boolean): boolean {
  return [...rulesOf(ruleSet?.forbidden), ...rulesOf(ruleSet?.allowed)].some(test);
}

function dependenciesOf(module: Fields): readonly Fields[] {
  const dependencies = listOf(module['dependencies']);

  if (!dependencies.every(isObject)) {
    throw new TypeError(`Dependency of ${String(module['source'])} is not an object`);
  }

  return dependencies;
}

function deriveCycles(modules: readonly Fields[], options: Options, index: GraphIndex): Fields[] {
  const cyclic =
    !options['skipAnalysisNotInRules'] ||
    hasRule(options.ruleSet, (rule) => ownsKey(rule.to, 'circular'));

  return modules.map((module) => ({
    ...module,
    dependencies: dependenciesOf(module).map((dependency) => {
      const cycle = cyclic ? index.getCycle(module['source'], dependency['resolved']) : [];

      return cycle.length > 0
        ? { ...dependency, circular: true, cycle }
        : { ...dependency, circular: false };
    }),
  }));
}

function dependentsIndex(modules: readonly Fields[]): Map<unknown, unknown[]> {
  const dependents = new Map<unknown, unknown[]>();

  const pairs = modules.flatMap((module) =>
    [...new Set(dependenciesOf(module).map(({ resolved }) => resolved))].map(
      (target) => [target, module['source']] as const,
    ),
  );

  for (const [target, source] of pairs) {
    addToGroup(dependents, target, source);
  }

  return dependents;
}

function addDependents(modules: readonly Fields[], options: Options): Fields[] {
  const wanted =
    !options['skipAnalysisNotInRules'] ||
    Boolean(options['metrics']) ||
    Boolean(options['reaches']) ||
    Boolean(options['focus']) ||
    hasRule(
      options.ruleSet,
      (rule) =>
        ownsKey(rule.module, 'numberOfDependentsLessThan') ||
        ownsKey(rule.module, 'numberOfDependentsMoreThan'),
    );

  if (!wanted) {
    return [...modules];
  }

  const dependents = dependentsIndex(modules);

  return modules.map((module) => ({
    ...module,
    dependents: [...(dependents.get(module['source']) ?? [])],
  }));
}

function deriveOrphans(modules: readonly Fields[], options: Options): Fields[] {
  if (
    options['skipAnalysisNotInRules'] &&
    !hasRule(options.ruleSet, (rule) => ownsKey(rule.from, 'orphan'))
  ) {
    return [...modules];
  }

  const dependents = dependentsIndex(modules);

  return modules.map((module) => {
    const known = module['dependents'];
    const orphan =
      listOf(module['dependencies']).length === 0 &&
      (known ? listOf(known).length === 0 : !dependents.has(module['source']));

    return { ...module, orphan };
  });
}

function addValidations(
  patterns: Patterns,
  modules: readonly Fields[],
  { ruleSet, validate }: { readonly ruleSet: RuleSet | undefined; readonly validate: unknown },
): Fields[] {
  if (!validate || ruleSet === undefined) {
    return modules.map((module) => ({
      ...module,
      valid: true,
      dependencies: dependenciesOf(module).map((dependency) => ({ ...dependency, valid: true })),
    }));
  }

  ruleSet.forbidden ||= [];
  const rules = rulesByUse(ruleSet);

  return modules.map((module) => {
    const validated = dependencyValidation(patterns, rules, module);

    return {
      ...module,
      ...validateModule(patterns, rules, module),
      dependencies: dependenciesOf(module).map((dependency) => ({
        ...dependency,
        ...validated(dependency),
      })),
    };
  });
}

export function analyzesLikeEngine(options: Options, environment: Environment): boolean {
  return (
    environment[ENGINE_SWITCH] !== 'off' &&
    environment['NITPICKER_ENGINE'] !== 'off' &&
    !options['metrics'] &&
    !fieldOf(options['focus'], 'path') &&
    !options['knownViolations'] &&
    (!options['validate'] || typeof options.ruleSet === 'object')
  );
}

function analyzeModules(modules: readonly Fields[], options: Options): Fields[] | undefined {
  const index = graphIndex(modules);
  const derivedOnInput = modules.some((module) =>
    DERIVED_ON_INPUT.some((key) => Object.hasOwn(module, key)),
  );

  if (derivedOnInput || !index.hasEveryTarget()) {
    return undefined;
  }

  const patterns = patternCache();
  const withCycles = deriveCycles(modules, options, index);
  const withOrphans = deriveOrphans(addDependents(withCycles, options), options);
  const reachable = deriveReachables({ patterns, index }, withOrphans, options.ruleSet);

  return addValidations(patterns, reachable, {
    ruleSet: options.ruleSet,
    validate: options['validate'],
  });
}

export function withEngineAnalysis(
  original: AnalyzeModules,
  environment: Environment,
): AnalyzeModules {
  return (modules, options) =>
    (analyzesLikeEngine(options, environment) ? analyzeModules(modules, options) : undefined) ??
    original(modules, options);
}
