import path from 'node:path';
import { readBlobTexts } from '../../../../core/diff/git/repository/blobs.mts';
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
/** A script or link with its text at head; no text when git could not read the blob. */
type ReadEntry = HeadEntry & { readonly text: string | undefined };

function entriesAtHead({ repositoryRoot, commitSha }: HeadCommit, folder: string): HeadEntry[] {
  const listed = runGit(repositoryRoot, ['ls-tree', '-r', '-z', commitSha, '--', `${folder}/`]);
  return listed.split('\0').flatMap((line) => {
    const { mode, blob, file } = TREE_ENTRY.exec(line)?.groups ?? {};
    return mode === undefined || blob === undefined || file === undefined
      ? []
      : [{ mode, blob, file: file.slice(folder.length + 1) }];
  });
}

/** Reads every build script and link of the folder through one `git cat-file --batch`. */
function scriptsAndLinksAtHead(repositoryRoot: string, entries: readonly HeadEntry[]): ReadEntry[] {
  const wanted = entries.filter(
    ({ mode, file }) => mode === LINK_MODE || (FILE_MODE.test(mode) && BUILD_SCRIPT.test(file)),
  );
  const texts = readBlobTexts(
    repositoryRoot,
    wanted.map(({ blob }) => blob),
  );
  return wanted.map((entry) => ({ ...entry, text: texts.get(entry.blob) }));
}

function leavesFolder(folder: string, { link, target }: { link: string; target: string }): boolean {
  const resolved = path.posix.join(folder, path.posix.dirname(link), target);
  return path.posix.isAbsolute(target) || !`${resolved}/`.startsWith(`${folder}/`);
}

/** An unread script or link counts as reaching out, so a read failure costs only the cone. */
function reachesOut(folder: string, { mode, file, text }: ReadEntry): boolean {
  if (text === undefined) {
    return true;
  }
  return mode === LINK_MODE
    ? leavesFolder(folder, { link: file, target: text })
    : READS_OUTSIDE_OR_UNRESOLVED.some((shape) => shape.test(text));
}

function reasonOf({ mode, text }: ReadEntry): string {
  if (text === undefined) {
    return 'may read a path';
  }
  return mode === LINK_MODE ? 'links to a path' : 'reads a path';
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
 * or `apply from`, a link leaving the folder, or a script git cannot read keeps the full checkout
 * with a note; other builds keep it silently. The checkout re-checks its links for the shapes
 * this prediction misses.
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
  const reaching = scriptsAndLinksAtHead(repositoryRoot, entriesAtHead(head, folder)).find(
    (entry) => reachesOut(folder, entry),
  );
  return reaching === undefined
    ? { cone: folder }
    : fullCheckout(folder, reaching.file, reasonOf(reaching));
}
