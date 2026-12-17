import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../../../../core/diff/git/repository/command.mts';

/** A sparse head checkout of `cone` is safe; `note` says why a build needs the full checkout. */
export type HeadCone = { readonly cone?: string | undefined; readonly note?: string | undefined };

const SETTINGS_FILES = ['settings.gradle', 'settings.gradle.kts'];
const BUILD_SCRIPTS = [':(glob)**/*.gradle', ':(glob)**/*.gradle.kts'];
const FOLDER_WITHOUT_PATTERN_ESCAPES = /^[\w@+-][\w.@+-]*(?:\/[\w@+-][\w.@+-]*)*$/u;
const LITERAL_ARGUMENT = String.raw`(?![\s"'(]|(?:rootProject\.)?file\s*\(\s*["'])`;
const READS_OUTSIDE_OR_UNRESOLVED = [
  /(?:^|[^\w.])\.\.(?:[/\\"']|$)/mu,
  /\bincludeFlat\b/u,
  /\b(?:parentFile|getParentFile|rootDir\.parent|projectDir\.parent)\b/u,
  new RegExp(String.raw`\bincludeBuild\b\s*(?:\(\s*)?${LITERAL_ARGUMENT}`, 'u'),
  new RegExp(String.raw`\bapply\b\s*(?:\(\s*)?from\s*[:=]\s*${LITERAL_ARGUMENT}`, 'u'),
];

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

/**
 * Picks the head cone of the Gradle build in `folder` (POSIX, from the repository root). Only a build
 * with its own settings file gets one, since Gradle stops looking upward there. A build script that
 * names `..`, a parent folder, `includeFlat`, or an `includeBuild` or `apply from` the scan cannot
 * resolve keeps the full checkout, with a note; so do Maven builds and the repository root, silently.
 */
export function gradleHeadCone(repositoryRoot: string, folder: string): HeadCone {
  const buildRoot = path.resolve(repositoryRoot, folder);
  if (
    folder === '.' ||
    !FOLDER_WITHOUT_PATTERN_ESCAPES.test(folder) ||
    !buildRoot.startsWith(`${repositoryRoot}${path.sep}`)
  ) {
    return {};
  }
  if (!SETTINGS_FILES.some((name) => existsSync(path.join(buildRoot, name)))) {
    return {};
  }
  const reaching = scriptsOf(buildRoot).find((script) => {
    const text = textOfFile(path.join(buildRoot, script));
    return READS_OUTSIDE_OR_UNRESOLVED.some((shape) => shape.test(text));
  });
  return reaching === undefined
    ? { cone: folder }
    : {
        note: `the head checkout of ${folder} is a full checkout because ${folder}/${reaching} reads a path outside ${folder}`,
      };
}
