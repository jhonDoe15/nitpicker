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

function sharedSegments(left: readonly string[], right: readonly string[]): readonly string[] {
  const differs = left.findIndex((segment, at) => segment !== right[at]);
  return differs === -1 ? left : left.slice(0, differs);
}

export function runSelection(environment: NodeJS.ProcessEnv): readonly string[] {
  const split = (runProjectsOf(environment)?.folders ?? []).map((folder) => folder.split(path.sep));
  const [first = []] = split;
  const base = split.reduce(sharedSegments, first.slice(0, -1)).length;
  return split.map((segments) => segments.slice(base).join('/')).toSorted();
}
