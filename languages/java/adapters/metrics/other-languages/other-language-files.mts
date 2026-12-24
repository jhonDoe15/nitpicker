import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import {
  OTHER_LANGUAGES_REPORT,
  parseSourceLines,
  type OtherLanguageClass,
} from '../../../builds/classes/other-languages.mts';
import { liesUnderRoot, underRoot } from '../../../builds/paths/module-path.mts';
import { packageOf, qualifiedClass } from '../../../ingest/class-names.mts';

type Project = {
  readonly reportRoot: string;
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
};
type SourceFile = { readonly file: string; readonly inFolder: string };

const SOURCE_FOLDER = /^src\/[^/]+\/(?:groovy|scala)\//u;
const JAVA_FOLDER = /(?:^|\/)src\/[^/]+\/java$/u;
const MAIN_FOLDER = /(?:^|\/)src\/main\//u;

function classesOf({ reportRoot }: Project): OtherLanguageClass[] {
  const report = path.join(reportRoot, OTHER_LANGUAGES_REPORT);
  return existsSync(report) ? parseSourceLines(readFileSync(report, 'utf8')) : [];
}

function relativeTo(root: string, file: string): string {
  return file.slice(underRoot(root, '').length);
}

function moduleFolders({ qualifier, sourceRoots }: Project): string[] {
  const beside = sourceRoots
    .filter((root) => JAVA_FOLDER.test(root))
    .map((root) => root.replace(JAVA_FOLDER, ''));
  return [...new Set([qualifier, ...beside])];
}

function sourceFilesOf(project: Project, files: readonly string[]): SourceFile[] {
  const folders = moduleFolders(project);
  return files.flatMap((file) => [
    ...folders
      .filter((folder) => liesUnderRoot(folder, file))
      .map((folder) => relativeTo(folder, file))
      .filter((inModule) => SOURCE_FOLDER.test(inModule))
      .map((inModule) => ({ file, inFolder: inModule.replace(SOURCE_FOLDER, '') })),
    ...project.sourceRoots
      .filter((root) => liesUnderRoot(root, file))
      .map((root) => ({ file, inFolder: relativeTo(root, file) })),
  ]);
}

function closest(left: SourceFile, right: SourceFile): number {
  return (
    right.inFolder.length - left.inFolder.length ||
    Number(MAIN_FOLDER.test(right.file)) - Number(MAIN_FOLDER.test(left.file))
  );
}

function fileOf(
  { className, sourceFile }: OtherLanguageClass,
  sources: readonly SourceFile[],
): string | undefined {
  const expected = path.posix.join('/', packageOf(className).replaceAll('.', '/'), sourceFile);
  const fitting = sources.filter(({ inFolder }) => expected.endsWith(`/${inFolder}`));
  const [first, ...others] = fitting;
  return (
    first && others.reduce((best, each) => (closest(each, best) < 0 ? each : best), first).file
  );
}

export function otherLanguageFiles(
  projectRoot: string,
  projects: readonly Project[],
): Map<string, string | undefined> {
  const read = projects
    .map((project) => ({ project, classes: classesOf(project) }))
    .filter(({ classes }) => classes.length > 0);
  const names = new Set(read.flatMap(({ classes }) => classes.map(({ sourceFile }) => sourceFile)));
  const files =
    names.size === 0
      ? []
      : projectFilePaths(projectRoot, { keepFile: (file) => names.has(path.posix.basename(file)) });
  return new Map(
    read.flatMap(({ project, classes }) => {
      const sources = sourceFilesOf(project, files);
      return classes.map((entry): [string, string | undefined] => [
        qualifiedClass(project.qualifier, entry.className),
        fileOf(entry, sources),
      ]);
    }),
  );
}
