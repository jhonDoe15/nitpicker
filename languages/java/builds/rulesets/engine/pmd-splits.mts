import { messageOf } from '../../../../../shared/values/readers.mts';
import { resolvedRulesets, rulesetReader, type ResolvedRule } from './pmd-catalog.mts';
import type { RulesetScope } from './pmd-render.mts';
import {
  appliesAtPmdVersion,
  needsWholeRun,
  projectRuleOnPmd,
  runsOnEngine,
  runsOnPmd,
} from './pmd-rule-parts.mts';

export type Split = RulesetScope & {
  readonly file: string;
  readonly name: string;
  readonly onEngine: readonly ResolvedRule[];
  readonly onPmd: readonly ResolvedRule[];
  readonly vouched: ReadonlySet<string>;
  readonly reasons: readonly string[];
};
export type SplitPlan = {
  readonly rulesets: readonly string[];
  readonly project: readonly string[];
  readonly overlaid: readonly string[];
  readonly pmdJar: string;
};
export type EngineSplits = {
  readonly splits: Map<string, Split>;
  readonly unsplit: readonly string[];
};

type Unresolved = { readonly unresolved: string };

export function withMore(text: string, more: number): string {
  return more === 0 ? text : `${text} and ${String(more)} more`;
}

function ruleReasons(rules: readonly ResolvedRule[]): Map<string, string> {
  return new Map(
    rules.flatMap((rule) => {
      const why = projectRuleOnPmd(rule);
      return why === undefined ? [] : [[rule.name, why] as const];
    }),
  );
}

function splitOf(
  file: string,
  resolve: ReturnType<typeof resolvedRulesets>,
  isProject: (rule: ResolvedRule) => boolean,
): Split | Unresolved {
  try {
    const { name, include, exclude, rules } = resolve(file);
    const kept = ruleReasons(rules.filter((rule) => appliesAtPmdVersion(rule) && isProject(rule)));
    const onEngine = rules.filter((rule) => runsOnEngine(rule) && !kept.has(rule.name));
    return {
      file,
      name,
      include,
      exclude,
      onEngine,
      onPmd: rules.filter((rule) => runsOnPmd(rule) || kept.has(rule.name)),
      vouched: new Set(onEngine.filter(isProject).map((rule) => rule.name)),
      reasons: [...kept].map(([rule, why]) => `${rule} of ${file} stays on PMD (${why})`),
    };
  } catch (error) {
    return { unresolved: messageOf(error) };
  }
}

/**
 * Every ruleset resolved and split into what the engine answers and what PMD keeps. A rule of the
 * project's own rulesets, or one the project overlays, is vouched: the engine hands it back unless it
 * stays inside what the parity cases prove. A project ruleset that cannot be resolved is listed in
 * `unsplit`, because PMD would have to run it whole.
 */
export function engineSplits(plan: SplitPlan): EngineSplits {
  const resolve = resolvedRulesets(rulesetReader(plan.pmdJar));
  const results = plan.rulesets.map((file) => {
    function isProject(rule: ResolvedRule): boolean {
      return plan.project.includes(file) || plan.overlaid.includes(rule.name);
    }
    return [file, splitOf(file, resolve, isProject)] as const;
  });
  return {
    splits: new Map(
      results.flatMap(([file, split]) => ('unresolved' in split ? [] : [[file, split]])),
    ),
    unsplit: results.flatMap(([file, split]) =>
      'unresolved' in split && plan.project.includes(file)
        ? [`the project ruleset ${file} cannot be split: ${split.unresolved}`]
        : [],
    ),
  };
}

/** `UnnecessaryWarningSuppression` needs every rule of a file in one run, which a split cannot give it. */
export function wholeRunOnEngine(plan: SplitPlan, splits: ReadonlyMap<string, Split>): boolean {
  const all = [...splits.values()];
  const partial =
    plan.rulesets.some((file) => !splits.has(file)) || all.some(({ onPmd }) => onPmd.length > 0);
  return !(
    partial && all.some(({ onEngine, onPmd }) => [...onEngine, ...onPmd].some(needsWholeRun))
  );
}
