import { randomUUID } from 'node:crypto';
import { valueOr } from '../../values/attempt/attempt.mts';
import { fieldOf, parseJson, textOf, textsOf } from '../../values/readers.mts';

const RUN_PROJECTS_ENV = 'NITPICKER_RUN_PROJECTS';
export const RUN_SCRATCH_ENVIRONMENT = 'NITPICKER_RUN_SCRATCH';

export type RunProjects = { readonly id: string; readonly folders: readonly string[] };

export function runProjectsEnvironment(folders: readonly string[]): NodeJS.ProcessEnv {
  return { [RUN_PROJECTS_ENV]: JSON.stringify({ id: randomUUID(), folders }) };
}

export function runProjectsOf(environment: NodeJS.ProcessEnv): RunProjects | undefined {
  return valueOr(() => {
    const value = parseJson(environment[RUN_PROJECTS_ENV] ?? '');
    return { id: textOf(fieldOf(value, 'id')), folders: textsOf(fieldOf(value, 'folders')) };
  }, undefined);
}
