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

function holding(base: string, folder: string): string {
  return path.relative(base, folder).startsWith('..') ? holding(path.dirname(base), folder) : base;
}

export function runSelection(environment: NodeJS.ProcessEnv): readonly string[] {
  const folders = runProjectsOf(environment)?.folders ?? [];
  const [first = ''] = folders;
  const base = folders.reduce(holding, path.dirname(first));
  return folders.map((folder) => path.relative(base, folder).split(path.sep).join('/')).toSorted();
}
