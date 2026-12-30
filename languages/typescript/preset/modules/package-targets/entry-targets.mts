import path from 'node:path';
import { stringLeaves } from '../production-imports.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

type PackageFields = Readonly<Record<string, unknown>>;

const ENTRY_FIELDS = ['source', 'types', 'typings', 'module', 'main'];
const OUTPUT_FOLDER = /^(?:dist|build|lib|out)\/(?:(?:esm|cjs|es|types)\/)?/u;
const SOURCE_EXTENSIONS = new Map([
  ['.d.ts', ['.ts', '.tsx']],
  ['.d.mts', ['.mts']],
  ['.d.cts', ['.cts']],
  ['.js', ['.ts', '.tsx', '.js', '.jsx']],
  ['.jsx', ['.tsx', '.jsx']],
  ['.mjs', ['.mts', '.mjs']],
  ['.cjs', ['.cts', '.cjs']],
]);
const DECLARATION = /\.d\.[cm]?ts$/u;

function subpathTargets(exported: unknown, subpath: string): string[] {
  const named =
    exported !== null && typeof exported === 'object'
      ? fieldOf(exported, `./${subpath}`)
      : undefined;
  return [...stringLeaves(named), subpath];
}

function hasSubpathKeys(root: unknown): boolean {
  return (
    root !== null &&
    typeof root === 'object' &&
    !Array.isArray(root) &&
    Object.keys(root).some((key) => key.startsWith('./'))
  );
}

export function entryTargets(fields: PackageFields, subpath: string): string[] {
  const exported = fields['exports'];
  if (subpath.length > 0) {
    return subpathTargets(exported, subpath);
  }
  const dot = fieldOf(exported, '.');
  const root =
    typeof exported === 'string' || Array.isArray(exported) || dot === undefined ? exported : dot;
  return [
    ...(hasSubpathKeys(root) ? [] : stringLeaves(root)),
    ...ENTRY_FIELDS.map((field) => fields[field]),
    'index.js',
  ].filter((target) => typeof target === 'string');
}

function withSourceExtensions(file: string): string[] {
  const mapped = [...SOURCE_EXTENSIONS].find(([ending]) => file.endsWith(ending));
  if (mapped === undefined) {
    return [file, ...['.ts', '.tsx'].map((ending) => `${file}${ending}`)];
  }
  const [extension, sourceEndings] = mapped;
  const stem = file.slice(0, -extension.length);
  return [
    ...(DECLARATION.test(file) ? [] : [file]),
    ...sourceEndings.map((ending) => `${stem}${ending}`),
  ];
}

export function sourceCandidates(target: string): string[] {
  const relative = path.posix.normalize(target).replace(/^\.\//u, '');
  const unbuilt = relative.replace(OUTPUT_FOLDER, '');
  const bases = [relative, ...(unbuilt === relative ? [] : [`src/${unbuilt}`, unbuilt])];
  return bases.flatMap(withSourceExtensions);
}
