import path from 'node:path';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { loadPackages } from '../../unused-api/workspace/packages.mts';

const VENDOR_FOLDER = '(?:^|/)(?:vendor|vendored|third[_-]party)/';

function isSameOrAncestor(directory: string, projectRoot: string): boolean {
  return directory === projectRoot || projectRoot.startsWith(`${directory}${path.sep}`);
}

export function gatedElsewherePattern(
  projectRoot: string,
  excludedGlobs: readonly string[],
): string {
  const root = path.resolve(projectRoot);
  const projects = loadPackages(root, { excludedGlobs })
    .packages.map(({ dir }) => path.resolve(dir))
    .filter((directory) => !isSameOrAncestor(directory, root))
    .map((directory) => path.relative(root, directory).split(path.sep).join('/'));
  return [...projects.map((relative) => `^${escapeRegExp(relative)}/`), VENDOR_FOLDER].join('|');
}
