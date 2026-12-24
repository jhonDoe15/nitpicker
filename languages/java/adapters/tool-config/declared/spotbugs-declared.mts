import path from 'node:path';
import type { XmlElement } from '../../../../../shared/ingest/report-records.mts';
import { missingProjectConfig as untypedMissingProjectConfig } from '../../../../../shared/conventions/tool-precedence.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { mavenTextsOf } from '../../../builds/narrowing/maven-sources.mts';
import { GRADLE_DIRECTORY } from '../../../catalog/java-build.mts';
import {
  declarationText,
  gradlePath,
  gradleSettings,
  mavenPath,
  mavenPluginDeclarations,
  mavenText,
  quotedStrings,
} from './declared-build.mts';
import { SPOTBUGS_LOOKED, spotbugsFilter } from './spotbugs/spotbugs-filter.mts';
import type {
  ChoiceContext,
  DeclaredBuild,
  Declaration,
  FoundSetting,
  Pom,
  ChoiceLayers,
  Script,
  SpotbugsLayers,
  ToolChoice,
  ToolSpec,
} from './declared-types.mts';

const OMIT_VISITORS = 'omitVisitors';
const EXPERIMENTAL = 'experimental';
const ONLY_ANALYZE = 'onlyAnalyze';
const EXCLUDE_FILTER = 'excludeFilter';
const THRESHOLD = 'threshold';
const DEFAULT_CHOICE = 'default';
const EFFORT = 'effort';
const VISITORS = 'visitors';

const missingProjectConfig: (tool: string, looked: string) => string = untypedMissingProjectConfig;

const MEDIUM = 'medium';
const EFFORTS = ['min', 'less', DEFAULT_CHOICE, 'more', 'max'];
const THRESHOLDS = ['high', MEDIUM, 'low', EXPERIMENTAL];
const THRESHOLD_NAMES = new Map([
  ['high', 'high'],
  [MEDIUM, MEDIUM],
  [DEFAULT_CHOICE, MEDIUM],
  ['low', 'low'],
  ['exp', EXPERIMENTAL],
  [EXPERIMENTAL, EXPERIMENTAL],
]);
export const NITPICKER_SPOTBUGS = {
  effort: DEFAULT_CHOICE,
  threshold: MEDIUM,
};
const DROPPING = ['includeFilter', ONLY_ANALYZE, VISITORS, OMIT_VISITORS, 'baselineFile'];
const GRADLE_CONTEXT = /spotbugs/iu;
const GRADLE_SKIP = /spotbugs\w*test/iu;
const MAVEN_PLUGIN = new Set(['spotbugs-maven-plugin']);
const MAVEN_DROPPING = new Map([
  ['includeFilterFile', 'includeFilter'],
  [ONLY_ANALYZE, ONLY_ANALYZE],
  [VISITORS, VISITORS],
  [OMIT_VISITORS, OMIT_VISITORS],
  ['excludeBugsFile', 'baselineFile'],
]);

function choiceIn(value: string, names: readonly string[]): string | undefined {
  const words = [...value.toLowerCase().matchAll(/[a-z]+/gu)].map(([word]) => word);
  return words.findLast((word) => names.includes(word));
}

function conditionalOf(found: FoundSetting): { readonly conditional?: true } {
  return found.conditional ? { conditional: true } : {};
}

function gradleDeclaration(found: FoundSetting): Declaration {
  const base = { file: found.file, text: found.text.trim(), ...conditionalOf(found) };
  if (found.name === EFFORT) {
    return { ...base, setting: EFFORT, value: choiceIn(found.value, EFFORTS) };
  }
  if (found.name === 'reportLevel') {
    const named = choiceIn(found.value, [...THRESHOLD_NAMES.keys()]);
    return {
      ...base,
      setting: THRESHOLD,
      value: named === undefined ? undefined : THRESHOLD_NAMES.get(named),
    };
  }
  if (found.name === EXCLUDE_FILTER) {
    return { ...base, setting: EXCLUDE_FILTER, path: gradlePath(found) };
  }
  return { ...base, setting: found.name, value: quotedStrings(found.value).join(',') };
}

function gradleDeclarations(scripts: readonly Script[]): Declaration[] {
  return gradleSettings(scripts, {
    context: GRADLE_CONTEXT,
    skip: GRADLE_SKIP,
    names: [EFFORT, 'reportLevel', EXCLUDE_FILTER, ...DROPPING],
  }).map(gradleDeclaration);
}

function mavenFilters(poms: readonly Pom[], pom: Pom, configuration: XmlElement): Declaration[] {
  return [
    ...mavenTextsOf(configuration, 'excludeFilterFile'),
    ...mavenTextsOf(configuration, 'excludeFilterFiles', 'excludeFilterFile'),
  ]
    .flatMap((text) => text.split(','))
    .filter((text) => text.trim() !== '')
    .map((text) => ({
      file: pom.file,
      text: `<excludeFilterFile>${text.trim()}</excludeFilterFile>`,
      setting: EXCLUDE_FILTER,
      path: mavenPath(poms, pom, text),
    }));
}

function thresholdOf(text: string): string | undefined {
  const named = choiceIn(text, [...THRESHOLD_NAMES.keys()]);
  return named === undefined ? undefined : THRESHOLD_NAMES.get(named);
}

function mavenChoices(poms: readonly Pom[], pom: Pom, configuration: XmlElement): Declaration[] {
  const effort = mavenTextsOf(configuration, EFFORT).map((text) => mavenText(poms, pom, text));
  const threshold = mavenTextsOf(configuration, THRESHOLD).map((text) =>
    mavenText(poms, pom, text),
  );
  return [
    ...effort.map((text) => ({ setting: EFFORT, value: choiceIn(text, EFFORTS), text })),
    ...threshold.map((text) => ({
      setting: THRESHOLD,
      value: thresholdOf(text),
      text,
    })),
    ...[...MAVEN_DROPPING].flatMap(([element, setting]) =>
      mavenTextsOf(configuration, element).map((text) => ({ setting, value: text, text })),
    ),
  ].map((declaration) => ({
    ...declaration,
    file: pom.file,
    text: `<${elementOf(declaration.setting)}>${declaration.text}</${elementOf(declaration.setting)}>`,
  }));
}

function elementOf(setting: string): string {
  return [...MAVEN_DROPPING].find(([, name]) => name === setting)?.[0] ?? setting;
}

function mavenDeclarations(poms: readonly Pom[]): Declaration[] {
  return mavenPluginDeclarations(poms, MAVEN_PLUGIN, ({ pom, configuration }) => [
    ...mavenChoices(poms, pom, configuration),
    ...mavenFilters(poms, pom, configuration),
  ]);
}

export function spotbugsDeclarations(build: DeclaredBuild): Declaration[] {
  return [...gradleDeclarations(build.scripts), ...mavenDeclarations(build.poms)];
}

function highest(
  declarations: readonly Declaration[],
  setting: string,
  order: readonly string[],
): string | undefined {
  const values = declarations.flatMap((declaration) =>
    declaration.setting === setting && typeof declaration.value === 'string'
      ? [declaration.value]
      : [],
  );
  return values.length === 0
    ? undefined
    : values.reduce((best, value) => (order.indexOf(value) > order.indexOf(best) ? value : best));
}

function raised({
  declarations,
  setting,
  order,
  projectWins,
}: {
  declarations: readonly Declaration[];
  setting: string;
  order: readonly string[];
  projectWins: boolean;
}): string {
  const nitpicker = textOf(fieldOf(NITPICKER_SPOTBUGS, setting));
  const declared = highest(declarations, setting, order);
  const applies =
    projectWins && declared !== undefined && order.indexOf(declared) > order.indexOf(nitpicker);
  return applies ? declared : nitpicker;
}

function notApplied(
  declarations: readonly Declaration[],
  { effort, threshold }: { effort: string; threshold: string },
): Declaration[] {
  return declarations.filter(
    (declaration) =>
      declaration.conditional === true ||
      DROPPING.includes(declaration.setting) ||
      (declaration.setting === EFFORT && declaration.value !== effort) ||
      (declaration.setting === THRESHOLD && declaration.value !== threshold),
  );
}

/**
 * The filter a `medium` run passes with `-low`: it keeps the priority-3 rows of the patterns the maintainers chose to
 * show (#3759) and drops every other priority-3 row, so the rest of the report is what `-medium` gives.
 */
export const LOW_PRIORITY_FILTER = path.join(GRADLE_DIRECTORY, 'security', 'low-priority.xml');

function thresholdArguments(threshold: string): string[] {
  return threshold === MEDIUM ? ['-low', '-exclude', LOW_PRIORITY_FILTER] : [`-${threshold}`];
}

export function spotbugsArguments(
  { effort, threshold }: { effort: string; threshold: string },
  filters: readonly string[] = [],
): string[] {
  return [
    `-effort:${effort}`,
    ...thresholdArguments(threshold),
    ...filters.flatMap((file) => ['-exclude', file]),
  ];
}

export function spotbugsLayers(
  declarations: readonly Declaration[],
  { projectWins }: { projectWins: boolean },
): SpotbugsLayers {
  const plain = declarations.filter((declaration) => declaration.conditional !== true);
  const effort = raised({ declarations: plain, setting: EFFORT, order: EFFORTS, projectWins });
  const threshold = raised({
    declarations: plain,
    setting: THRESHOLD,
    order: THRESHOLDS,
    projectWins,
  });
  return {
    effort,
    threshold,
    filters: plain.filter((declaration) => declaration.setting === EXCLUDE_FILTER),
    notApplied: notApplied(declarations, { effort, threshold }),
  };
}

function spotbugsChoice(build: DeclaredBuild, { layers, root }: ChoiceContext): ToolChoice {
  const declarations = spotbugsDeclarations(build);
  if (declarations.length === 0) {
    throw new Error(missingProjectConfig('spotbugs', SPOTBUGS_LOOKED));
  }
  const layered = spotbugsLayers(declarations, { projectWins: !layers.nitpickerFirst });
  const filters = layered.filters.map((filter) => spotbugsFilter(filter, root));
  return { arguments: spotbugsArguments(layered, filters), files: filters };
}

function spotbugsNotice(declarations: readonly Declaration[], layers: ChoiceLayers): string[] {
  const layered = spotbugsLayers(declarations, { projectWins: !layers.nitpickerFirst });
  if (layered.notApplied.length === 0) {
    return [];
  }
  const skipped = layered.notApplied.map(
    (declaration) => `${declarationText(declaration)} (${declaration.file})`,
  );
  return [
    `SpotBugs runs with effort ${layered.effort} and threshold ${layered.threshold}, plus your exclude filters; not applied from your build: ${skipped.join(', ')}`,
  ];
}

export const SPOTBUGS: ToolSpec = {
  label: 'SpotBugs',
  declarations: spotbugsDeclarations,
  choice: spotbugsChoice,
  notice: spotbugsNotice,
};
