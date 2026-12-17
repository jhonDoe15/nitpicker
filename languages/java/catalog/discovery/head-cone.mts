import { readFileSync, statSync } from 'node:fs';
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

const BUILD_SCRIPTS = [':(glob)**/*.gradle', ':(glob)**/*.gradle.kts'];
const FOLDER_WITHOUT_PATTERN_ESCAPES = /^[\w@+-][\w.@+-]*(?:\/[\w@+-][\w.@+-]*)*$/u;
const LITERAL_ARGUMENT = String.raw`(?![\s"'(]|(?:rootProject\.)?file\s*\(\s*["'])`;
const READS_OUTSIDE_OR_UNRESOLVED = [
  /(?:^|[^\w.])\.\.(?:[/\\"']|$)/mu,
  /\bincludeFlat\b/u,
  /\b(?:parentFile|getParentFile|(?:rootDir|projectDir|settingsDir)\.parent)\b/u,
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

const LINK_ENTRY = /^120000 (?<blob>\w+) \d+\t(?<link>.+)$/u;

function scriptsOf(buildRoot: string): string[] {
  const listed = runGit(buildRoot, [
    'ls-files',
    '-z',
    '--cached',
    '--others',
    '--exclude-standard',
    '--',
    ...BUILD_SCRIPTS,
  ]);
  return listed.split('\0').filter(Boolean);
}

function textOfFile(file: string): string {
  return statSync(file, { throwIfNoEntry: false })?.isFile() === true
    ? readFileSync(file, 'utf8')
    : '';
}

function leavesFolder(folder: string, { link, target }: { link: string; target: string }): boolean {
  const resolved = path.posix.join(folder, path.posix.dirname(link), target);
  return path.posix.isAbsolute(target) || !`${resolved}/`.startsWith(`${folder}/`);
}

function trackedLinkLeaving(buildRoot: string, folder: string): string | undefined {
  const entries = runGit(buildRoot, ['ls-files', '-s', '-z']).split('\0');
  const links = entries.flatMap((entry) => {
    const { blob, link } = LINK_ENTRY.exec(entry)?.groups ?? {};
    return blob === undefined || link === undefined
      ? []
      : [{ link, target: runGit(buildRoot, ['cat-file', 'blob', blob]) }];
  });
  return links.find((entry) => leavesFolder(folder, entry))?.link;
}

function scriptReaching(buildRoot: string): string | undefined {
  return scriptsOf(buildRoot).find((script) => {
    const text = textOfFile(path.join(buildRoot, script));
    return READS_OUTSIDE_OR_UNRESOLVED.some((shape) => shape.test(text));
  });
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
 * Picks the head cone of `folder` (POSIX, from the repository root): only a java preset built with
 * Gradle from its own settings file, both as the head commit holds them, where Gradle stops
 * looking upward. A script that names `..`, a parent folder, `includeFlat`, or an unresolvable
 * `includeBuild` or `apply from`, or a tracked link leaving the folder, keeps the full checkout
 * with a note; other builds keep it silently.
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
  const script = scriptReaching(buildRoot);
  if (script !== undefined) {
    return fullCheckout(folder, script, 'reads a path');
  }
  const link = trackedLinkLeaving(buildRoot, folder);
  return link === undefined ? { cone: folder } : fullCheckout(folder, link, 'links to a path');
}
