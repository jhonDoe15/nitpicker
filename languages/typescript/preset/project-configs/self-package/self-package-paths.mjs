import { existsSync, lstatSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mjs';
import { ancestorDirectories } from '../../../../../shared/filesystem.mjs';
import { fieldsOf, parseJson, textOf } from '../../../../../shared/values/readers.mjs';
const CONDITIONS = ['types', 'import', 'default', 'require', 'node'];
const ENTRY_FIELDS = ['types', 'typings', 'main'];
function packageManifest(projectDirectory) {
  const file = path.join(projectDirectory, 'package.json');
  if (!existsSync(file)) {
    return undefined;
  }
  try {
    return fieldsOf(parseJson(readFileSync(file, 'utf8')));
  } catch {
    return undefined;
  }
}
function isSymbolicLink(file) {
  try {
    return lstatSync(file).isSymbolicLink();
  } catch {
    return false;
  }
}
export function isLinkedWorkspacePackage(projectDirectory, name) {
  return ancestorDirectories(path.dirname(path.resolve(projectDirectory))).some((directory) =>
    isSymbolicLink(path.join(directory, 'node_modules', name)),
  );
}
function exportTarget(value) {
  if (typeof value === 'string') {
    return value;
  }
  if (Array.isArray(value)) {
    return value.map(exportTarget).find((target) => target !== undefined);
  }
  if (typeof value !== 'object' || value === null) {
    return undefined;
  }
  const fields = fieldsOf(value);
  return CONDITIONS.map((condition) => exportTarget(fields[condition])).find(
    (target) => target !== undefined,
  );
}
function relativeTarget(target) {
  return target.startsWith('./') || target.startsWith('../') ? target : `./${target}`;
}
function exportedPaths(name, exports) {
  const fields = fieldsOf(exports);
  const keys = Object.keys(fields);
  const subpaths = keys.length > 0 && keys.every((key) => key.startsWith('.'));
  const entries = subpaths ? Object.entries(fields) : [['.', exports]];
  const mapped = entries.flatMap(([subpath, value]) => {
    const target = exportTarget(value);
    const specifier = subpath === '.' ? name : `${name}/${subpath.replace(/^\.\//u, '')}`;
    return target === undefined ? [] : [[specifier, [relativeTarget(target)]]];
  });
  return Object.fromEntries(mapped);
}
function entryPaths(name, manifest) {
  const entry = ENTRY_FIELDS.map((field) => textOf(manifest[field])).find(Boolean);
  return {
    ...(entry === undefined ? {} : { [name]: [relativeTarget(entry)] }),
    [`${name}/*`]: ['./*'],
  };
}
export function selfPackagePaths(projectDirectory) {
  const manifest = packageManifest(projectDirectory);
  const name = textOf(manifest?.['name']);
  if (
    manifest === undefined ||
    name === undefined ||
    !isLinkedWorkspacePackage(projectDirectory, name)
  ) {
    return undefined;
  }
  return manifest['exports'] === undefined
    ? entryPaths(name, manifest)
    : exportedPaths(name, manifest['exports']);
}
function inheritedPaths(config, projectDirectory, typescript) {
  const parsed = typescript.parseJsonConfigFileContent(
    config,
    { ...typescript.sys, readDirectory: () => [] },
    projectDirectory,
  );
  const { paths, pathsBasePath } = parsed.options;
  if (paths === undefined) {
    return {};
  }
  const base = textOf(pathsBasePath) ?? projectDirectory;
  return Object.fromEntries(
    Object.entries(paths).map(([key, targets]) => [
      key,
      targets.map((target) => path.resolve(base, target)),
    ]),
  );
}
export function withSelfPackagePaths(text, projectDirectory, typescript = lazyTypeScriptApi) {
  const self = selfPackagePaths(projectDirectory);
  if (self === undefined || Object.keys(self).length === 0) {
    return text;
  }
  const config = fieldsOf(parseJson(text));
  const compilerOptions = fieldsOf(config['compilerOptions']);
  const own = compilerOptions['paths'];
  const known =
    own === undefined ? inheritedPaths(config, projectDirectory, typescript()) : fieldsOf(own);
  const added = Object.fromEntries(Object.entries(self).filter(([key]) => !(key in known)));
  if (Object.keys(added).length === 0) {
    return text;
  }
  const paths = { ...known, ...added };
  return `${JSON.stringify({ ...config, compilerOptions: { ...compilerOptions, paths } }, null, 2)}\n`;
}
