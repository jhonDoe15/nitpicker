import { existsSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { runGit } from '../../../../core/diff/git/repository/command.mts';

/** A sparse head checkout of `cone` is safe; `note` says why a build needs the full checkout. */
export type HeadCone = { readonly cone?: string | undefined; readonly note?: string | undefined };

const SETTINGS_FILES = ['settings.gradle', 'settings.gradle.kts'];
const BUILD_SCRIPTS = [':(glob)**/*.gradle', ':(glob)**/*.gradle.kts'];
// Folder names that need no escaping in a cone pattern file; anything else keeps the full checkout.
const PLAIN_FOLDER = /^[\w@+-][\w.@+-]*(?:\/[\w@+-][\w.@+-]*)*$/u;
const LITERAL_ARGUMENT = String.raw`(?![\s"'(]|(?:rootProject\.)?file\s*\(\s*["'])`;
// Shapes of a Gradle script that read outside its build folder, or a path the scan cannot resolve.
const REACHES_OUT = [
  /(?:^|[^\w.])\.\.(?:[/\\"']|$)/mu,
  /\bincludeFlat\b/u,
  /\b(?:parentFile|getParentFile|rootDir\.parent|projectDir\.parent)\b/u,
  new RegExp(String.raw`\bincludeBuild\b\s*\(?\s*${LITERAL_ARGUMENT}`, 'u'),
  new RegExp(String.raw`\bapply\b\s*\(?\s*from\s*[:=]\s*${LITERAL_ARGUMENT}`, 'u'),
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
 * Picks the sparse cone for the head checkout of the Gradle build in `folder`, a POSIX path from
 * the repository root. Only a build with its own settings file gets a cone, since Gradle stops
 * looking upward there; Maven builds, other presets and the repository root keep the full checkout.
 * A build script that names `..`, a parent folder, `includeFlat`, or an `includeBuild` or
 * `apply from` the scan cannot resolve keeps the full checkout too, with a note, because the build
 * would read a file the sparse checkout leaves out.
 */
export function gradleHeadCone(repositoryRoot: string, folder: string): HeadCone {
  const buildRoot = path.join(repositoryRoot, ...folder.split('/'));
  if (
    folder === '.' ||
    !PLAIN_FOLDER.test(folder) ||
    !SETTINGS_FILES.some((name) => existsSync(path.join(buildRoot, name)))
  ) {
    return {};
  }
  const reaching = scriptsOf(buildRoot).find((script) => {
    const text = textOfFile(path.join(buildRoot, script));
    return REACHES_OUT.some((shape) => shape.test(text));
  });
  return reaching === undefined
    ? { cone: folder }
    : {
        note: `the head checkout of ${folder} is a full checkout because ${folder}/${reaching} reads a path outside ${folder}`,
      };
}
