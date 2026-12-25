import {
  builtInExcludedGlobs,
  exceptionEntries,
  executedTestRoots,
  sourceRoots,
  testRoots,
  thresholdDefaults,
  thresholdsOf,
} from './base-config-views.mts';
import { canonicalRule } from '../../../shared/exceptions/rule-names.mts';
import { sameJson } from '../../../shared/config.mts';
import { fieldOf, objectOf, textsOf } from '../../../shared/values/readers.mts';
import { rulesAcceptedByBoth } from '../../../shared/project-rules/families/rule-choices.mts';
import type {
  BaseConfig as PolicyConfig,
  ExceptionEntry,
  LayoutConfig,
} from './base-config-views.mts';

const COMPILER_KEY = 'compiler';

type PythonConfig = NonNullable<PolicyConfig['python']>;
type MutableConfig = { -readonly [K in keyof PolicyConfig]: PolicyConfig[K] };

const NAME_LIST_KEYS: readonly ('exclude' | 'disable')[] = ['exclude', 'disable'];
const UNSET_ROOTS = { sourceRoots, testRoots: executedTestRoots };
const DEFAULT_LAYOUT: Readonly<Record<string, readonly string[]>> = {
  sourceRoots,
  testRoots,
  excludedGlobs: builtInExcludedGlobs,
  entryPoints: [],
};

function union(base: readonly string[], head: readonly string[]): string[] {
  return [...new Set([...base, ...head])];
}

function common(base: readonly string[], head: readonly string[]): string[] {
  return base.filter((entry) => head.includes(entry));
}

function layoutList(layout: LayoutConfig, key: string): readonly string[] | undefined {
  const value = layout[key];
  return Array.isArray(value) ? textsOf(value) : undefined;
}

function coveringLayout(baseLayout: LayoutConfig, headLayout: LayoutConfig): LayoutConfig {
  const roots = Object.fromEntries(
    Object.entries(UNSET_ROOTS).map(([key, unset]) => [
      key,
      union(layoutList(baseLayout, key) ?? unset, layoutList(headLayout, key) ?? unset),
    ]),
  );
  const excludedGlobs = common(
    baseLayout.excludedGlobs ?? builtInExcludedGlobs,
    headLayout.excludedGlobs ?? builtInExcludedGlobs,
  );
  const entryPoints = common(baseLayout.entryPoints ?? [], headLayout.entryPoints ?? []);
  return Object.fromEntries(
    Object.entries({ ...roots, excludedGlobs, entryPoints }).filter(
      ([key, value]) =>
        Object.hasOwn(baseLayout, key) ||
        (Object.hasOwn(headLayout, key) && !sameJson(value, DEFAULT_LAYOUT[key])),
    ),
  );
}

function sameScope(left: ExceptionEntry, right: ExceptionEntry): boolean {
  return (
    canonicalRule(left.rule) === canonicalRule(right.rule) &&
    left.function === right.function &&
    left.name === right.name
  );
}

function commonExceptions(
  base: readonly ExceptionEntry[],
  head: readonly ExceptionEntry[] = [],
): ExceptionEntry[] {
  return base
    .map((entry) => ({
      ...entry,
      paths: entry.paths.filter((glob) =>
        head.some((other) => sameScope(entry, other) && other.paths.includes(glob)),
      ),
    }))
    .filter(({ paths }) => paths.length > 0);
}

function stricterThresholds(
  defaults: Readonly<Record<string, number>>,
  base: Readonly<Record<string, number>> = {},
  head: Readonly<Record<string, number>> = {},
): Record<string, number> {
  return Object.fromEntries(
    union(Object.keys(base), Object.keys(head)).map((key) => {
      const limits = [base[key] ?? defaults[key], head[key] ?? defaults[key]].filter(
        (limit) => limit !== undefined,
      );
      return [key, limits.reduce((lowest, limit) => Math.min(lowest, limit))];
    }),
  );
}

function stricterLists(baseConfig: PolicyConfig, headConfig: PolicyConfig): MutableConfig {
  const covering: MutableConfig = {};
  for (const key of NAME_LIST_KEYS) {
    const inBase = baseConfig[key];
    if (inBase !== undefined) {
      covering[key] = common(inBase, headConfig[key] ?? []);
    }
  }
  if (baseConfig.exceptions !== undefined) {
    covering.exceptions = commonExceptions(
      exceptionEntries(baseConfig.exceptions),
      exceptionEntries(headConfig.exceptions),
    );
  }
  if (baseConfig.thresholds !== undefined || headConfig.thresholds !== undefined) {
    covering.thresholds = stricterThresholds(
      thresholdDefaults(baseConfig.preset),
      thresholdsOf(baseConfig.thresholds),
      thresholdsOf(headConfig.thresholds),
    );
  }
  const python = stricterPython(baseConfig.python, headConfig.python);
  if (python !== undefined) {
    covering.python = python;
  }
  return covering;
}

function stricterRules(baseConfig: PolicyConfig, headConfig: PolicyConfig): PolicyConfig {
  return baseConfig.rules === undefined
    ? {}
    : { rules: rulesAcceptedByBoth(baseConfig.rules, headConfig.rules) };
}

function stricterPython(
  base: PolicyConfig['python'],
  head: PolicyConfig['python'] = {},
): MutableConfig['python'] {
  const { exceptions, entryPoints } = base ?? {};
  if (exceptions === undefined && entryPoints === undefined) {
    return undefined;
  }
  const exceptionsPart =
    exceptions === undefined ? {} : { exceptions: stillExcepted(exceptions, head) };
  return {
    ...base,
    ...exceptionsPart,
    ...(entryPoints === undefined
      ? {}
      : { entryPoints: common(entryPoints, head.entryPoints ?? []) }),
  };
}

function stillExcepted(
  base: NonNullable<PythonConfig['exceptions']>,
  head: PythonConfig,
): ExceptionEntry[] {
  return commonExceptions(exceptionEntries(base), exceptionEntries(head.exceptions));
}

const HEAD_ANALYSIS_KEYS = ['duplicates', 'history'];

function withHeadAnalysisSettings(
  baseConfig: PolicyConfig,
  headConfig: PolicyConfig,
): PolicyConfig {
  return {
    ...Object.fromEntries(
      Object.entries(baseConfig).filter(
        ([key]) => !HEAD_ANALYSIS_KEYS.includes(key) || Object.hasOwn(headConfig, key),
      ),
    ),
    ...Object.fromEntries(
      HEAD_ANALYSIS_KEYS.filter((key) => Object.hasOwn(headConfig, key)).map((key) => [
        key,
        headConfig[key],
      ]),
    ),
  };
}

function withHeadCompiler(baseConfig: PolicyConfig, headConfig: PolicyConfig): PolicyConfig {
  const compiler = fieldOf(fieldOf(headConfig.tools, 'typescript'), COMPILER_KEY);
  const baseTypeScript = fieldOf(baseConfig.tools, 'typescript');
  if (fieldOf(baseTypeScript, COMPILER_KEY) === compiler) {
    return baseConfig;
  }
  const typescript = Object.fromEntries(
    Object.entries(objectOf(baseTypeScript) ?? {}).filter(([key]) => key !== COMPILER_KEY),
  );
  const tools = {
    ...baseConfig.tools,
    typescript: compiler === undefined ? typescript : { ...typescript, compiler },
  };
  return { ...baseConfig, tools };
}

export function baseConfigCoveringHead(
  baseConfig: PolicyConfig,
  headConfig: PolicyConfig,
): PolicyConfig {
  const layout = coveringLayout(baseConfig.layout ?? {}, headConfig.layout ?? {});
  const covering = {
    ...baseConfig,
    ...stricterLists(baseConfig, headConfig),
    ...stricterRules(baseConfig, headConfig),
  };
  if (Object.keys(layout).length > 0) {
    covering.layout = layout;
  }
  return withHeadCompiler(withHeadAnalysisSettings(covering, headConfig), headConfig);
}
