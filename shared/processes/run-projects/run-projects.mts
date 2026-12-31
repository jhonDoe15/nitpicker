import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { valueOr } from '../../values/attempt/attempt.mts';
import { fieldOf, parseJson, textOf, textsOf } from '../../values/readers.mts';

const RUN_PROJECTS_ENV = 'NITPICKER_RUN_PROJECTS';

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

export function runSelection(environment: NodeJS.ProcessEnv): readonly string[] {
  const [first, ...rest] = runProjectsOf(environment)?.folders ?? [];
  if (first === undefined) {
    return [];
  }
  let base = path.dirname(first);
  while (rest.some((folder) => path.relative(base, folder).startsWith('..'))) {
    base = path.dirname(base);
  }
  return [first, ...rest]
    .map((folder) => path.relative(base, folder).split(path.sep).join('/'))
    .toSorted();
}
