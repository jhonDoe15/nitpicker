import {
  headPolicyEnvironment,
  resolveHeadPolicy,
  withHeadPolicyFile,
} from '../preset/head-policy.mts';
import { resolveLayoutFor } from '../preset/layout.mts';
import type { HeadPolicyFile, ToolSettings } from '../preset/typed/head-policy-types.mts';
import {
  changedFiles,
  collectFixFiles,
  readBytes,
  rewrittenPaths,
  splitByEncoding,
} from '../../../core/fix/tool-steps/fix-files.mts';
import { linkNote, undecodableNote } from '../../../core/fix/tool-steps/fix-notes.mts';
import { runRecipes } from '../../../core/fix/engine/run-recipes.mts';
import { SHARED_RECIPES } from '../../../core/fix/recipes/shared-recipes.mts';
import { sharedInputs } from '../../../core/fix/recipes/shared-inputs.mts';
import type { RecipeResult } from '../../../core/fix/typed/views/fix-views.mts';
import type { Bytes } from '../../../core/fix/typed/command-types.mts';
import type {
  FixFile,
  FixOutcome,
  FixSettings,
  FixStep,
} from '../../../core/fix/typed/fix-types.mts';
import { TYPESCRIPT_RECIPES } from './recipes/typescript-recipes.mts';
import { fixTargets } from './fix-targets.mts';
import { type KnipFixSettings, knipFixStep } from './dead-code/knip-fix-step.mts';
import { codeFixStep } from './code-fixes/code-fix-step.mts';
import { eslintFixStep } from './eslint-fix.mts';
import { prettierFixStep } from './prettier-fix.mts';
import type { Layout } from './typed/fix-views.mts';
import { PACKAGE_MANIFEST_PATH } from '../../../shared/patterns/file-patterns.mts';

type HeadPolicy = HeadPolicyFile;
type PolicySettings = Omit<KnipFixSettings, 'headPolicy' | 'layout'> & {
  readonly headPolicy: HeadPolicy;
  readonly layout: Layout;
  readonly eslintSettings: ToolSettings | undefined;
};
type StepInput = {
  readonly decodable: readonly FixFile[];
  readonly targets: Targets;
  readonly before: Bytes;
  readonly mergeBaseSha: string | undefined;
};
type Targets = {
  readonly isEslintFile: (name: string) => boolean;
  readonly isPrettierFile: (name: string) => boolean;
};

const PRETTIER_RULE = 'prettier-format/prettier/prettier';
function isManifest(name: string): boolean {
  return PACKAGE_MANIFEST_PATH.test(name);
}

function findingsField(steps: readonly FixStep[]): { readonly fixedFindings?: readonly string[] } {
  const fixedFindings = steps.flatMap((step) => step.fixedFindings ?? []);
  return fixedFindings.length === 0 ? {} : { fixedFindings };
}

function presetOf(config: unknown): string {
  if (typeof config !== 'object' || config === null || !('preset' in config)) {
    return 'typescript';
  }
  return typeof config.preset === 'string' ? config.preset : 'typescript';
}

function recipeRun({
  settings,
  files,
  accepts,
  inputs,
}: {
  readonly settings: PolicySettings;
  readonly files: readonly FixFile[];
  readonly accepts: (name: string) => boolean;
  readonly inputs: object;
}): RecipeResult {
  return runRecipes({
    projectRoot: settings.projectRoot,
    files,
    recipes: [...TYPESCRIPT_RECIPES, ...SHARED_RECIPES],
    writer: settings.writer,
    preset: presetOf(settings.config),
    selectedRules: settings.selectedRules,
    accepts,
    inputs: {
      ...inputs,
      layout: settings.layout,
      headPolicy: settings.headPolicy,
      policyEnvironment: settings.policyEnvironment,
    },
  });
}

function fixSteps(
  settings: PolicySettings,
  { decodable, targets, before, mergeBaseSha }: StepInput,
): FixStep[] {
  const eslintFiles = decodable.filter(({ path: name }) => targets.isEslintFile(name));
  const formatted = decodable.filter(({ path: name }) => targets.isPrettierFile(name));
  const { selectedRules } = settings;
  return [
    codeFixStep(settings, eslintFiles),
    knipFixStep(
      settings,
      decodable.filter(({ path: name }) => targets.isEslintFile(name) || isManifest(name)),
    ),
    eslintFixStep(settings, eslintFiles),
    prettierFixStep(
      settings,
      selectedRules.length === 0 || selectedRules.includes(PRETTIER_RULE)
        ? formatted
        : changedFiles(settings.projectRoot, formatted, before),
      mergeBaseSha,
    ),
  ];
}

function fixWithPolicy(settings: PolicySettings): FixOutcome {
  const { repositoryRoot, projectRoot, baseRef, scope, layout, selectedRules } = settings;
  const targets = fixTargets(layout);
  function accepts(name: string): boolean {
    return (
      !layout.isExcluded(name) &&
      (targets.isEslintFile(name) || targets.isPrettierFile(name) || isManifest(name))
    );
  }
  const { comparison, files, links } = collectFixFiles({
    repositoryRoot,
    projectRoot,
    baseRef,
    scope,
    allFiles: settings.allFiles,
    accepts,
  });
  const before = readBytes(projectRoot, files);
  const shared = sharedInputs({ projectRoot, headPolicy: settings.headPolicy, selectedRules });
  const recipes = recipeRun({ settings, files, accepts, inputs: shared.inputs });
  const { files: decodable, undecodable } = splitByEncoding(projectRoot, recipes.files);
  const steps = fixSteps(settings, {
    decodable,
    targets,
    before,
    mergeBaseSha: comparison.mergeBaseSha,
  });
  return {
    fixedFiles: rewrittenPaths(projectRoot, files, before),
    ...findingsField([recipes, ...steps]),
    toolErrors: [
      ...shared.toolErrors,
      ...recipes.toolErrors,
      ...steps.flatMap(({ toolErrors }) => toolErrors),
    ],
    notes: [
      ...recipes.notes,
      ...steps.flatMap(({ notes }) => notes),
      ...undecodableNote(undecodable),
      ...linkNote(links),
    ],
  };
}

function isHeadPolicy(value: unknown): value is HeadPolicy {
  return typeof value === 'object' && value !== null;
}

function policyOf(settings: { readonly headPolicy: unknown }): HeadPolicy {
  return isHeadPolicy(settings.headPolicy) ? settings.headPolicy : resolveHeadPolicy();
}

export function fixTypeScript(
  settings: Omit<FixSettings, 'selectedRules'> & { readonly selectedRules?: readonly string[] },
): FixOutcome {
  const headPolicy = policyOf(settings);
  return withHeadPolicyFile(headPolicy, (policyFile) =>
    fixWithPolicy({
      ...settings,
      selectedRules: settings.selectedRules ?? [],
      headPolicy,
      layout: resolveLayoutFor(headPolicy),
      eslintSettings: headPolicy.tools?.eslint,
      knipSettings: headPolicy.tools?.['knip'],
      policyEnvironment: headPolicyEnvironment(policyFile),
    }),
  );
}
