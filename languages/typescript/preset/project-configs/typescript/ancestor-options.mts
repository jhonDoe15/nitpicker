import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { libNames, parsedTsconfig } from '../../modules/tsconfig-files.mts';
import { ambientFilesOf } from './ambient/ambient-files.mts';
import { coveringAncestorTsconfig, nearestAncestorTsconfig } from './ancestor-tsconfig.mts';

const JSX_NAMES: ReadonlyMap<number, string> = new Map([
  [1, 'preserve'],
  [2, 'react'],
  [3, 'react-native'],
  [4, 'react-jsx'],
  [5, 'react-jsxdev'],
]);

function ancestorOptions(file: string): Record<string, unknown> {
  const { options } = parsedTsconfig(file);
  const jsx = options.jsx === undefined ? undefined : JSX_NAMES.get(options.jsx);
  const lib = libNames(file);
  return {
    ...(jsx === undefined ? {} : { jsx }),
    ...(options.jsxImportSource === undefined ? {} : { jsxImportSource: options.jsxImportSource }),
    ...(lib === undefined ? {} : { lib }),
  };
}

export function withAncestorSourceOptions(text: string, projectDirectory: string): string {
  const ancestor = nearestAncestorTsconfig(projectDirectory);
  if (ancestor === undefined) {
    return text;
  }
  const options = ancestorOptions(ancestor);
  if (Object.keys(options).length === 0) {
    return text;
  }
  const config = fieldsOf(parseJson(text));
  const compilerOptions = { ...fieldsOf(config['compilerOptions']), ...options };
  return `${JSON.stringify({ ...config, compilerOptions }, null, 2)}\n`;
}

/** The parent tsconfig whose ambient files a project without a tsconfig of its own is checked with. */
export function ambientAncestor(projectDirectory: string): string | undefined {
  const covering = coveringAncestorTsconfig(projectDirectory);
  return covering === undefined
    ? nearestAncestorTsconfig(projectDirectory)
    : path.resolve(projectDirectory, covering.extended);
}

/** The parent tsconfig's ambient files outside the project, in the order in which that tsconfig loads them. */
export function ancestorAmbientFiles(
  projectDirectory: string,
  environment?: Environment,
): string[] {
  const ancestor = ambientAncestor(projectDirectory);
  if (ancestor === undefined) {
    return [];
  }
  const directory = path.resolve(projectDirectory);
  return ambientFilesOf(ancestor, environment)
    .map((file) => path.relative(directory, file))
    .filter((relative) => relative.startsWith(`..${path.sep}`))
    .map((relative) => relative.split(path.sep).join('/'));
}

export function withRootFiles(text: string, files: readonly string[]): string {
  if (files.length === 0) {
    return text;
  }
  const config = fieldsOf(parseJson(text));
  const listed = Array.isArray(config['files']) ? listOf(config['files']) : [];
  return `${JSON.stringify({ ...config, files: [...listed, ...files] }, null, 2)}\n`;
}
