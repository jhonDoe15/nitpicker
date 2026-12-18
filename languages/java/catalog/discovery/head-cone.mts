import path from 'node:path';
import { runGit } from '../../../../core/diff/git/repository/command.mts';
import { fieldOf, optionalText } from '../../../../shared/values/readers.mts';
import { describeBuildFiles } from '../java-build.mts';
import { GRADLE_SETTINGS } from './included-builds.mts';

/** A sparse head checkout of `cone` is safe; `note` says why a build needs the full checkout. */
export type HeadCone = { readonly cone?: string | undefined; readonly note?: string | undefined };
/** The project's preset and its configured `java.buildTool`, which together pick the build. */
export type HeadBuild = {
  readonly preset: string | undefined;
  readonly buildTool: string | undefined;
};
/** The repository and the commit its head checkout holds. */
export type HeadCommit = { readonly repositoryRoot: string; readonly commitSha: string };

const BUILD_SCRIPT = /\.gradle(?:\.kts)?$/u;
const FOLDER_WITHOUT_PATTERN_ESCAPES = /^[\w@+-][\w.@+-]*(?:\/[\w@+-][\w.@+-]*)*$/u;
const LITERAL_ARGUMENT = String.raw`(?![\s"'(]|(?:rootProject\.)?file\s*\(\s*["'])`;
const READS_OUTSIDE_OR_UNRESOLVED = [
  /(?:^|[^\w.])\.\.(?:[/\\"']|$)/mu,
  /\bincludeFlat\b/u,
  /\b(?:parentFile|getParentFile|resolveSibling)\b|\.(?:parent|getParent)\b/u,
  new RegExp(String.raw`\bincludeBuild\b\s*(?:\(\s*)?${LITERAL_ARGUMENT}`, 'u'),
  new RegExp(String.raw`\bapply\b\s*(?:\(\s*)?from\s*[:=]\s*${LITERAL_ARGUMENT}`, 'u'),
];
/** The `java.buildTool` a project config sets, as a field to spread into its plan. */
export function configuredJavaBuildTool(config: { readonly java?: object } | undefined): {
  readonly javaBuildTool?: string;
} {
  const javaBuildTool = optionalText(fieldOf(config?.java, 'buildTool'));
  return javaBuildTool === undefined ? {} : { javaBuildTool };
}

const TREE_ENTRY = /^(?<mode>\d+) \w+ (?<blob>\w+)\t(?<file>.+)$/su;
const LINK_MODE = '120000';
const FILE_MODE = /^100/u;

type HeadEntry = { readonly mode: string; readonly blob: string; readonly file: string };

function entriesAtHead({ repositoryRoot, commitSha }: HeadCommit, folder: string): HeadEntry[] {
  const listed = runGit(repositoryRoot, ['ls-tree', '-r', '-z', commitSha, '--', `${folder}/`]);
  return listed.split('\0').flatMap((line) => {
    const { mode, blob, file } = TREE_ENTRY.exec(line)?.groups ?? {};
    return mode === undefined || blob === undefined || file === undefined
      ? []
      : [{ mode, blob, file: file.slice(folder.length + 1) }];
  });
}

function textAtHead(repositoryRoot: string, { blob }: HeadEntry): string {
  return runGit(repositoryRoot, ['cat-file', 'blob', blob]);
}

function leavesFolder(folder: string, { link, target }: { link: string; target: string }): boolean {
  const resolved = path.posix.join(folder, path.posix.dirname(link), target);
  return path.posix.isAbsolute(target) || !`${resolved}/`.startsWith(`${folder}/`);
}

function linkLeaving(
  repositoryRoot: string,
  folder: string,
  entries: readonly HeadEntry[],
): string | undefined {
  return entries.find(
    (entry) =>
      entry.mode === LINK_MODE &&
      leavesFolder(folder, { link: entry.file, target: textAtHead(repositoryRoot, entry) }),
  )?.file;
}

function scriptReaching(repositoryRoot: string, entries: readonly HeadEntry[]): string | undefined {
  return entries.find((entry) => {
    if (!(FILE_MODE.test(entry.mode) && BUILD_SCRIPT.test(entry.file))) {
      return false;
    }
    const text = textAtHead(repositoryRoot, entry);
    return READS_OUTSIDE_OR_UNRESOLVED.some((shape) => shape.test(text));
  })?.file;
}

function filesAtHead({ repositoryRoot, commitSha }: HeadCommit, folder: string): Set<string> {
  const listed = runGit(repositoryRoot, [
    'ls-tree',
    '-z',
    '--name-only',
    commitSha,
    '--',
    `${folder}/`,
  ]);
  return new Set(
    listed
      .split('\0')
      .filter(Boolean)
      .map((file) => path.posix.basename(file)),
  );
}

function isGradleJavaBuildAtHead(head: HeadCommit, folder: string, build: HeadBuild): boolean {
  if (build.preset !== 'java') {
    return false;
  }
  const files = filesAtHead(head, folder);
  return (
    GRADLE_SETTINGS.some((name) => files.has(name)) &&
    (build.buildTool ?? describeBuildFiles(files).tool) === 'gradle'
  );
}

function fullCheckout(folder: string, file: string, reason: string): HeadCone {
  return {
    note: `the head checkout of ${folder} is a full checkout because ${folder}/${file} ${reason} outside ${folder}`,
  };
}

/**
 * Picks the head cone of `folder` (POSIX, from the repository root) for a java Gradle build with
 * its own settings file, reading scripts, links and build files from the head commit. A script
 * naming `..`, a parent accessor, `resolveSibling`, `includeFlat`, an unresolvable `includeBuild`
 * or `apply from`, or a link leaving the folder keeps the full checkout with a note; other builds
 * keep it silently. The checkout re-checks its links for the shapes this prediction misses.
 */
export function gradleHeadCone(head: HeadCommit, folder: string, build: HeadBuild): HeadCone {
  const { repositoryRoot } = head;
  const buildRoot = path.resolve(repositoryRoot, folder);
  if (
    folder === '.' ||
    !FOLDER_WITHOUT_PATTERN_ESCAPES.test(folder) ||
    !buildRoot.startsWith(`${repositoryRoot}${path.sep}`) ||
    !isGradleJavaBuildAtHead(head, folder, build)
  ) {
    return {};
  }
  const entries = entriesAtHead(head, folder);
  const script = scriptReaching(repositoryRoot, entries);
  if (script !== undefined) {
    return fullCheckout(folder, script, 'reads a path');
  }
  const link = linkLeaving(repositoryRoot, folder, entries);
  return link === undefined ? { cone: folder } : fullCheckout(folder, link, 'links to a path');
}
