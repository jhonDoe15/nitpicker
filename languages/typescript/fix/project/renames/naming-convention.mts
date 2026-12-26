import { lintRecipe, type PlanRequest } from '../plan/lint-recipe.mts';
import { exportsName, symbolReferenceProblem } from '../edits/declines.mts';
import { inCasing } from '../model/names.mts';
import { productionScope } from '../model/project-model.mts';
import { renameEdits } from '../edits/symbol-rename.mts';
import { verifyEdits } from '../edits/verify-edits.mts';
import {
  isReactProject,
  readDependencyNames,
} from '../../../preset/eslint-config/scope-support.mts';
import {
  namingConvention,
  usesRouteHandlerFramework,
} from '../../../preset/eslint-config/policy/naming/naming-convention.mts';
import type { FixContext, Planned } from '../typed/project-types.mts';

const MESSAGE = /name `([^`]+)` must match one of the following formats: ([^\n]+)$/u;
const UNDERSCORES = /^_*/u;

function expectedName(
  message: string,
): { readonly name: string; readonly expected: string } | undefined {
  const [, name, formats] = MESSAGE.exec(message) ?? [];
  if (name === undefined || formats === undefined) {
    return undefined;
  }
  const format = String(formats.split(', ')[0]);
  const prefix = String(UNDERSCORES.exec(name)?.[0]);
  const converted = inCasing(name.slice(prefix.length), format);
  return converted === undefined || converted === ''
    ? undefined
    : { name, expected: prefix + converted };
}

function optionsFor(context: FixContext): readonly unknown[] {
  const { projectRoot, inputs = {} } = context;
  return namingConvention({
    react: isReactProject({ projectRoot, react: inputs.headPolicy?.react ?? {} }),
    routeHandlers: usesRouteHandlerFramework(readDependencyNames(projectRoot)),
  }).slice(1);
}

export function planMessage({ context, project, name, message }: PlanRequest): Planned | undefined {
  const wanted = expectedName(message.message);
  if (message.messageId !== 'doesNotMatchFormat' || wanted === undefined) {
    return undefined;
  }
  const renamed = renameEdits(project, {
    name,
    offset: message.start,
    newName: wanted.expected,
    accepts: context.accepts,
  });
  if (renamed.declined !== undefined) {
    return renamed;
  }
  const problem = exportsName(project, name, wanted.name)
    ? symbolReferenceProblem(project, { target: name, exportName: wanted.name })
    : undefined;
  const unsafe = problem ?? verifyEdits(context, project, renamed.edits);
  return unsafe === undefined ? { edits: renamed.edits } : { declined: unsafe };
}

export const namingConventionRecipe = lintRecipe({
  id: 'typescript-naming-convention',
  ruleId: 'naming-convention',
  scopeOf: (context) => productionScope(context.inputs),
  optionsOf: optionsFor,
  planMessage,
});
