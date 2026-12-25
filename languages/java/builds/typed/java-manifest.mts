import { fieldsOf, textsOf } from '../../../../shared/values/readers.mts';

export type JavaManifest = {
  readonly sourceRoots?: readonly string[] | undefined;
  readonly testSourceRoots?: readonly string[] | undefined;
  readonly resourceRoots?: readonly string[] | undefined;
  readonly kotlinSourceRoots?: readonly string[] | undefined;
  readonly kotlinTestSourceRoots?: readonly string[] | undefined;
  readonly kotlinExcludedFiles?: readonly string[] | undefined;
  readonly [field: string]: unknown;
};

export type ModuleReport = {
  readonly key: string;
  readonly path: string;
  readonly dir: string;
  readonly reportRoot: string;
  readonly manifest: JavaManifest;
};

export type ProjectReport = Omit<ModuleReport, 'path'>;

export const KOTLIN_EXCLUDED_FILES = 'kotlinExcludedFiles';
export const MANIFEST_LISTS = [
  'sourceRoots',
  'testSourceRoots',
  'resourceRoots',
  'kotlinSourceRoots',
  'kotlinTestSourceRoots',
  KOTLIN_EXCLUDED_FILES,
];

export function javaManifestOf(value: unknown): JavaManifest {
  const fields = fieldsOf(value);
  const lists = MANIFEST_LISTS.filter((list) => Object.hasOwn(fields, list));
  return { ...fields, ...Object.fromEntries(lists.map((list) => [list, textsOf(fields[list])])) };
}
