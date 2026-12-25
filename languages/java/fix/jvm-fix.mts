import { fixerError } from '../../../core/fix/tool-steps/commands/fix-command.mts';
import {
  excludedBy,
  changedFiles,
  collectFixFiles,
  readBytes,
  rewrittenPaths,
} from '../../../core/fix/tool-steps/fix-files.mts';
import { SHARED_RECIPES } from '../../../core/fix/recipes/shared-recipes.mts';
import { linkNote } from '../../../core/fix/tool-steps/fix-notes.mts';
import { runRecipes } from '../../../core/fix/engine/run-recipes.mts';
import { sharedInputs } from '../../../core/fix/recipes/shared-inputs.mts';
import type { Bytes } from '../../../core/fix/typed/command-types.mts';
import type {
  FixFile,
  FixOutcome,
  FixSettings,
  FixStep,
} from '../../../core/fix/typed/fix-types.mts';
import { isGeneratedJvm } from '../adapters/generated/generated-sources.mts';
import { declaredSourceRoots } from '../adapters/notices/declared-roots.mts';
import { inJvmSourceSets } from '../adapters/notices/outside-roots-notice.mts';
import { defineRecipes } from '../../../core/fix/engine/recipes.mts';
import { errorPronePatch } from './errorprone/run/error-prone-step.mts';
import { type PatchEntries, errorProneRecipes } from './errorprone/recipes/error-prone-recipes.mts';
import { JVM_RECIPES } from './recipes/jvm-recipes.mts';
import { SPRING_CONFIG_FILE } from './recipes/spring/config/config-targets.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { formatSteps, namedFormatterFiles } from './format/format-steps.mts';
import { callUntyped } from '../adapters/typed/java-values.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../shared/values/readers.mts';

type JvmSettings = FixSettings & { readonly environment?: Environment };
type RecipeRequest = {
  readonly settings: JvmSettings;
  readonly files: readonly FixFile[];
  readonly accepts: (name: string) => boolean;
  readonly patchEntries: PatchEntries;
};

const JAVA_FILE = /\.java$/u;
const KOTLIN_FILE = /\.kt$/u;
const GRADLE_BUILD_FILE = /(?:^|\/)build\.gradle(?:\.kts)?$/u;
const UNRUN_TESTS_RULE = 'test-runtime/test-not-run';
const springConfigFile: RegExp = SPRING_CONFIG_FILE;
const jvmRecipes: readonly unknown[] = JVM_RECIPES;
const sharedRecipes: readonly unknown[] = SHARED_RECIPES;

function patchAttempt(
  settings: JvmSettings,
  files: readonly FixFile[],
  mergeBaseSha: string | undefined,
): FixStep & { readonly entries: PatchEntries } {
  try {
    return { toolErrors: [], notes: [], entries: errorPronePatch(settings, files, mergeBaseSha) };
  } catch (error) {
    return {
      toolErrors: [callUntyped(fixerError, 'error-prone-fix', error)],
      notes: [],
      entries: new Map(),
    };
  }
}

function recipeRun({ settings, files, accepts, patchEntries }: RecipeRequest) {
  const { selectedRules } = settings;
  const shared = sharedInputs({
    projectRoot: settings.projectRoot,
    headPolicy: fieldsOf(settings.headPolicy),
    selectedRules,
  });
  const recipes =
    settings.recipes ??
    callUntyped(defineRecipes, [
      ...jvmRecipes,
      ...sharedRecipes,
      ...errorProneRecipes(patchEntries),
    ]);
  const run = runRecipes({
    projectRoot: settings.projectRoot,
    files,
    recipes: listOf(recipes),
    writer: settings.writer,
    preset: textOf(fieldOf(settings.config, 'preset')),
    selectedRules,
    accepts,
    inputs: shared.inputs,
  });
  return { ...run, toolErrors: [...shared.toolErrors, ...run.toolErrors] };
}

function acceptsOf({
  projectRoot,
  headPolicy,
  config,
  selectedRules,
}: JvmSettings): (name: string) => boolean {
  const excluded = callUntyped(excludedBy, fieldOf(headPolicy, 'exclude'));
  const withKotlin = fieldOf(config, 'preset') === 'kotlin';
  const withBuildFiles = selectedRules.includes(UNRUN_TESTS_RULE);
  const roots = declaredSourceRoots(projectRoot);
  function isExcluded(name: string): boolean {
    return callUntyped(excluded, name) === true;
  }
  return function accepts(name: string): boolean {
    return (
      (springConfigFile.test(name) && !isExcluded(name)) ||
      (withBuildFiles && GRADLE_BUILD_FILE.test(name) && !isExcluded(name)) ||
      ((JAVA_FILE.test(name) || (withKotlin && KOTLIN_FILE.test(name))) &&
        !isExcluded(name) &&
        callUntyped(inJvmSourceSets, name, roots) === true &&
        callUntyped(isGeneratedJvm, projectRoot, name) !== true)
    );
  };
}

function notesOf(steps: readonly FixStep[]): string[] {
  return steps.flatMap(({ notes }) => notes);
}

function fixFilesOf(settings: JvmSettings, accepts: (name: string) => boolean) {
  const { repositoryRoot, projectRoot, baseRef, scope, allFiles } = settings;
  return collectFixFiles({ repositoryRoot, projectRoot, baseRef, scope, accepts, allFiles });
}

function filesToFormat(
  settings: JvmSettings,
  files: readonly FixFile[],
  before: Bytes,
): readonly FixFile[] {
  if (settings.selectedRules.length === 0) {
    return files;
  }
  const chosen = new Set(
    [
      ...changedFiles(settings.projectRoot, files, before),
      ...namedFormatterFiles(settings, files),
    ].map(({ path: name }) => name),
  );
  return files.filter(({ path: name }) => chosen.has(name));
}

export function fixJvm(settings: JvmSettings): FixOutcome {
  const { projectRoot, selectedRules } = settings;
  const accepts = acceptsOf(settings);
  const { comparison, files, links } = fixFilesOf(settings, accepts);
  if (files.length === 0 && selectedRules.length === 0) {
    return { fixedFiles: [], toolErrors: [], notes: linkNote(links) };
  }
  const before = readBytes(projectRoot, files);
  const patch = patchAttempt(settings, files, comparison.mergeBaseSha);
  const recipes = recipeRun({ settings, files, accepts, patchEntries: patch.entries });
  const formatted = filesToFormat(settings, recipes.files, before);
  const outcomes = formatSteps(settings, formatted, comparison.mergeBaseSha);
  return {
    fixedFiles: rewrittenPaths(projectRoot, files, before),
    fixedFindings: recipes.fixedFindings,
    toolErrors: [patch, recipes, ...outcomes].flatMap(({ toolErrors }) => toolErrors),
    notes: [...notesOf([patch, recipes, ...outcomes]), ...linkNote(links)],
  };
}
