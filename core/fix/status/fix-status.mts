import { defineRecipes } from '../engine/recipes.mts';
import { SHARED_RECIPES } from '../recipes/shared-recipes.mts';
import { languageRecipes } from '../../languages/reference-sources.mts';
import { concatenated } from '../typed/fix-types.mts';
import { FORMATTER_RULES } from './tool-fixers.mts';
import { SELECTED_FIXER_RULES } from './selected-fixers.mts';
import { PRESETS } from '../../../shared/reference/entry.mts';
import { fieldOf, textsOf } from '../../../shared/values/readers.mts';
import { FIX_RANK, FIX_STATUS } from '../../../shared/reference/fix-status.mts';
import { matcherOf, recipeListings, type Fields } from './status-types.mts';
import type {
  FixStatusSources,
  PresetRule,
  RecipeListing,
  RuleMatcher,
  RuleRef,
} from '../typed/fix-types.mts';

export const EVERY_RECIPE = defineRecipes(concatenated(languageRecipes(), SHARED_RECIPES));

export const DEFAULT_FIX_SOURCES: FixStatusSources = {
  recipes: recipeListings(EVERY_RECIPE),
  formatters: FORMATTER_RULES,
  selected: SELECTED_FIXER_RULES,
};

function namesRule(entry: RuleMatcher, { tool, rule }: RuleRef) {
  const tools = [entry.tool, ...textsOf(entry.findingTools)];
  if (!tools.includes(tool)) {
    return false;
  }
  return entry.pattern === undefined
    ? entry.rule === rule
    : entry.rule === rule || new RegExp(entry.pattern, 'u').test(rule);
}

function recipeStatus(entry: RuleMatcher, preset: string, recipes: readonly RecipeListing[]) {
  const own = recipes.filter(
    ({ presets, rules }) =>
      presets.includes(preset) && rules.some((rule) => namesRule(entry, rule)),
  );
  if (own.some(({ safety }) => safety === 'safe')) {
    return FIX_STATUS.automatic;
  }
  return own.length === 0 ? FIX_STATUS.none : FIX_STATUS.review;
}

function isListed(entry: RuleMatcher, preset: string, rules: readonly PresetRule[]) {
  return rules.some(({ presets, ...rule }) => presets.includes(preset) && namesRule(entry, rule));
}

function toolFixerStatus(entry: RuleMatcher, preset: string, formatters: readonly PresetRule[]) {
  if (entry.fixableIn?.includes(preset) || isListed(entry, preset, formatters)) {
    return FIX_STATUS.automatic;
  }
  return entry.suggestedIn?.includes(preset) === true ? FIX_STATUS.review : FIX_STATUS.none;
}

function selectedFixerStatus(
  entry: RuleMatcher,
  preset: string,
  selected: readonly PresetRule[] = [],
) {
  const own = selected.filter(
    ({ presets, ...rule }) => presets.includes(preset) && namesRule(entry, rule),
  );
  if (own.some(({ safety }) => safety === 'safe')) {
    return FIX_STATUS.automatic;
  }
  return own.length === 0 ? FIX_STATUS.none : FIX_STATUS.review;
}

export function fixStatusFor(
  entry: RuleMatcher,
  preset: string,
  sources: FixStatusSources = DEFAULT_FIX_SOURCES,
): string | undefined {
  const statuses = [
    recipeStatus(entry, preset, sources.recipes),
    toolFixerStatus(entry, preset, sources.formatters),
    selectedFixerStatus(entry, preset, sources.selected),
  ];
  return FIX_RANK.findLast((status) => statuses.includes(status));
}

export function withFixStatus(
  { fixableIn, suggestedIn, ...entry }: Fields,
  sources: FixStatusSources = DEFAULT_FIX_SOURCES,
): Fields {
  const withHint = matcherOf({ ...entry, fixableIn, suggestedIn });
  return {
    ...entry,
    fix: Object.fromEntries(
      PRESETS.filter((preset) => fieldOf(fieldOf(entry, 'analyzers'), preset) !== undefined).map(
        (preset) => [preset, fixStatusFor(withHint, preset, sources)],
      ),
    ),
  };
}
