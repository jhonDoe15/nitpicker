import path from 'node:path';
import { lintRecipe, type PlanRequest } from '../plan/lint-recipe.mts';
import { nearestManifest } from '../../../preset/eslint-plugin/rules/dependencies/package-manifest.mts';
import { moveToDependencies } from './manifest-move.mts';
import type { FixContext, Planned, ProjectEdit } from '../typed/project-types.mts';
import { composed, declined } from '../edits/text-edits.mts';
import { productionScope } from '../model/project-model.mts';
import { fieldOf, parseJson as parseJsonText } from '../../../../../shared/values/readers.mts';

const MESSAGE = /^(\S+) is only a devDependency/u;

function parseJson(text: string): { json?: unknown; error?: unknown } {
  try {
    return { json: parseJsonText(text) };
  } catch (error) {
    return { error };
  }
}

function movedValid(text: string, edits: readonly ProjectEdit[], packageName: string): boolean {
  const before = parseJson(text);
  const after = parseJson(composed(text, edits));
  if (before.json === undefined || after.json === undefined) {
    return false;
  }
  return (
    fieldOf(fieldOf(after.json, 'dependencies'), packageName) ===
      fieldOf(fieldOf(before.json, 'devDependencies'), packageName) &&
    fieldOf(fieldOf(after.json, 'devDependencies'), packageName) === undefined
  );
}

function manifestOf(context: FixContext, name: string): string | undefined {
  const found = nearestManifest(path.dirname(path.resolve(context.projectRoot, name)));
  return found?.kind === 'manifest'
    ? path.relative(context.projectRoot, found.file).split(path.sep).join('/')
    : undefined;
}

function movingEdits(
  context: FixContext,
  manifest: string,
  packageName: string,
): readonly ProjectEdit[] | undefined {
  const text = context.read(manifest);
  const edits = text === undefined ? undefined : moveToDependencies(manifest, text, packageName);
  return text !== undefined &&
    edits !== undefined &&
    context.accepts(manifest) &&
    movedValid(text, edits, packageName)
    ? edits
    : undefined;
}

export function planMessage({ context, name, message }: PlanRequest): Planned | undefined {
  const packageName = MESSAGE.exec(message.message)?.[1];
  const manifest = packageName === undefined ? undefined : manifestOf(context, name);
  if (manifest === undefined || packageName === undefined) {
    return undefined;
  }
  const edits = movingEdits(context, manifest, packageName);
  return edits === undefined
    ? declined(`${manifest} has no devDependencies entry for ${packageName} that --fix can move`)
    : { edits };
}

export const noDevDependencyInProductionRecipe = lintRecipe({
  id: 'typescript-no-dev-dependency-in-production',
  ruleId: 'no-dev-dependency-in-production',
  exclusive: true,
  scopeOf: (context) => productionScope(context.inputs),
  planMessage,
});
