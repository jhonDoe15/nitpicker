import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';
import { isPackageReportFolder } from '../../layout/code-files/report-folders.mts';
import { type ProgramRequest, projectProgramInputs } from '../../unused-api/program.mts';

export const PAGE_FILE = /\.(?:x?html|htm|php|ejs|hbs|njk|erb|twig)$/iu;
const COMPONENT = /\.(?:vue|svelte|astro|mdx)$/u;
const SCRIPT = /(?<!\.d)\.(?:[cm]?[jt]s|[jt]sx)$/u;
const CONFIG = /^(?:[tj]sconfig.*\.json|.*\.config\.[cm]?[jt]s)$/u;

function isUnder(file: string, folder: string): boolean {
  return file.startsWith(`${folder}${path.sep}`);
}

function topmost(directories: readonly string[]): string | undefined {
  return directories.find((dir) => !directories.some((other) => isUnder(dir, other)));
}

function besidePackages({ projectRoot, packagesInfo }: ProgramRequest): string[] {
  const { packages } = packagesInfo;
  const names = packages.filter(({ dir }) => dir === projectRoot).map(({ name }) => name);
  const written = [`${path.basename(projectRoot)}/`, ...names.filter(Boolean)];
  function isNaming(file: string): boolean {
    const text = readFileSync(file, 'utf8');
    return written.some((name) => text.includes(name));
  }
  function hasAlias(dir: string): boolean {
    return readdirSync(dir).some((name) => CONFIG.test(name) && isNaming(path.join(dir, name)));
  }
  const directories = new Set(packages.map(({ dir }) => dir));
  const above = [...directories].filter((dir) => isUnder(projectRoot, dir));
  const top = topmost(above);
  if (top === undefined) {
    return [];
  }
  const beside = [...directories].filter((dir) => dir !== projectRoot && !above.includes(dir));
  const aliasing = new Set<string | undefined>(beside.filter((dir) => hasAlias(dir)));
  const shared = new Set<string | undefined>(above);
  return projectFilesUnder(top, { skipDirectory: isPackageReportFolder }).filter((file) => {
    const isPage = PAGE_FILE.test(file) || COMPONENT.test(file);
    if (!(isPage || SCRIPT.test(file))) {
      return false;
    }
    const owner = ancestorDirectories(path.dirname(file)).find((dir) => directories.has(dir));
    return aliasing.has(owner) || ((isPage || shared.has(owner)) && isNaming(file));
  });
}

/**
 * The files outside this package that may import it: those the program takes in, pages and components anywhere in
 * the workspace, scripts of no package, and packages whose own configuration names this one, since an alias can hide
 * the import.
 */
export function outsideImporters(request: ProgramRequest): string[] {
  const projectRoot = path.resolve(request.projectRoot);
  const importing = projectProgramInputs(request).rootNames;
  const files = new Set([...importing, ...besidePackages({ ...request, projectRoot })]);
  return [...files].filter((file) => !isUnder(path.resolve(file), projectRoot));
}
