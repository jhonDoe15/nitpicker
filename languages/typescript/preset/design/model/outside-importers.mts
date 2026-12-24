import { readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder } from '../../../../../shared/project-files/project-files.mts';
import { isPackageReportFolder } from '../../layout/code-files/report-folders.mts';
import { type ProgramRequest, projectProgramInputs } from '../../unused-api/program.mts';

export const PAGE_FILE = /\.(?:x?html|htm|php|ejs|hbs|njk|erb|twig)$/u;
const COMPONENT = /\.(?:vue|svelte|astro|mdx)$/u;
const SCRIPT = /(?<!\.d)\.(?:[cm]?[jt]s|[jt]sx)$/u;

function isUnder(file: string, folder: string): boolean {
  return file.startsWith(`${folder}${path.sep}`);
}

/** Pages and components anywhere in the workspace, and the scripts that belong to none of its packages. */
function besidePackages({ projectRoot, packagesInfo }: ProgramRequest): string[] {
  const directories = packagesInfo.packages.map(({ dir }) => dir);
  const top = directories
    .filter((dir) => isUnder(projectRoot, dir))
    .toSorted((left, right) => left.length - right.length)[0];
  if (top === undefined) {
    return [];
  }
  const nested = directories.filter((dir) => !isUnder(projectRoot, dir));
  const own = packagesInfo.packages.find(({ dir }) => dir === projectRoot)?.name ?? '';
  const names = [`${path.basename(projectRoot)}/`, own].filter((name) => name !== '');
  return projectFilesUnder(top, { skipDirectory: isPackageReportFolder })
    .filter(
      (file) =>
        PAGE_FILE.test(file) ||
        COMPONENT.test(file) ||
        (SCRIPT.test(file) && !nested.some((dir) => isUnder(file, dir))),
    )
    .filter((file) => {
      const text = readFileSync(file, 'utf8');
      return names.some((name) => text.includes(name));
    });
}

/** The files outside this package that import it, by any path. */
export function outsideImporters(request: ProgramRequest): string[] {
  const projectRoot = path.resolve(request.projectRoot);
  const importing = projectProgramInputs(request).rootNames;
  const files = new Set([...importing, ...besidePackages({ ...request, projectRoot })]);
  return [...files].filter((file) => !isUnder(path.resolve(file), projectRoot));
}
