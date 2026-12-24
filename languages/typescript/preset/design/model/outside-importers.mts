import { readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';
import { isPackageReportFolder } from '../../layout/code-files/report-folders.mts';
import { type ProgramRequest, projectProgramInputs } from '../../unused-api/program.mts';

export const PAGE_FILE = /\.(?:x?html|htm|php|ejs|hbs|njk|erb|twig)$/iu;
const COMPONENT = /\.(?:vue|svelte|astro|mdx)$/u;
const SCRIPT = /(?<!\.d)\.(?:[cm]?[jt]s|[jt]sx)$/u;
const CONFIG = /^(?:[tj]sconfig.*\.json|.*\.config\.[cm]?[jt]s)$/u;
const WRITTEN_PATH = /["'`][^"'`\n]*\/[^"'`\n]*["'`]/gu;

type Written = { readonly stamp: string; readonly paths: string };

const writtenPaths = new Map<string, Written>();

/** The quoted paths of a file, kept while the file stays as it is, since every package asks for them. */
function pathsIn(file: string): string {
  const stats = statSync(file, { throwIfNoEntry: false });
  const stamp = `${String(stats?.mtimeMs)}:${String(stats?.size)}`;
  const known = writtenPaths.get(file);
  if (known?.stamp === stamp) {
    return known.paths;
  }
  const text = stats?.isFile() === true ? readFileSync(file, 'utf8') : '';
  const paths = (text.match(WRITTEN_PATH) ?? []).join('\n');
  writtenPaths.set(file, { stamp, paths });
  return paths;
}

function isUnder(file: string, folder: string): boolean {
  return file.startsWith(`${folder}${path.sep}`);
}

function folderOwner(directories: ReadonlySet<string>): (folder: string) => string | undefined {
  const owners = new Map<string, string | undefined>();
  function ownerOf(folder: string): string | undefined {
    if (directories.has(folder) || path.dirname(folder) === folder) {
      return directories.has(folder) ? folder : undefined;
    }
    if (!owners.has(folder)) {
      owners.set(folder, ownerOf(path.dirname(folder)));
    }
    return owners.get(folder);
  }
  return ownerOf;
}

/**
 * Pages and components anywhere in the workspace, the scripts that belong to none of its packages, and those of a
 * package whose own configuration names this one, since an alias can hide the import.
 */
function besidePackages({ projectRoot, packagesInfo }: ProgramRequest): string[] {
  const directories = packagesInfo.packages.map(({ dir }) => dir);
  const above = directories.filter((dir) => isUnder(projectRoot, dir));
  const top = above.toSorted((left, right) => left.length - right.length)[0];
  if (top === undefined) {
    return [];
  }
  const own = packagesInfo.packages.find(({ dir }) => dir === projectRoot)?.name ?? '';
  const names = [`${path.basename(projectRoot)}/`, own].filter((name) => name !== '');
  const isNaming = (file: string) => names.some((name) => pathsIn(file).includes(name));
  const aliasing = new Set(
    directories.filter(
      (dir) =>
        dir !== projectRoot &&
        !above.includes(dir) &&
        readdirSync(dir).some((name) => CONFIG.test(name) && isNaming(path.join(dir, name))),
    ),
  );
  const ownerOf = folderOwner(new Set(directories));
  return projectFilesUnder(top, { skipDirectory: isPackageReportFolder }).filter((file) => {
    const isPage = PAGE_FILE.test(file) || COMPONENT.test(file);
    if (!isPage && !SCRIPT.test(file)) {
      return false;
    }
    const owner = ownerOf(path.dirname(file)) ?? top;
    return aliasing.has(owner) || ((isPage || above.includes(owner)) && isNaming(file));
  });
}

/** The files outside this package that import it, by any path. */
export function outsideImporters(request: ProgramRequest): string[] {
  const projectRoot = path.resolve(request.projectRoot);
  const importing = projectProgramInputs(request).rootNames;
  const files = new Set([...importing, ...besidePackages({ ...request, projectRoot })]);
  return [...files].filter((file) => !isUnder(path.resolve(file), projectRoot));
}
