import { execFileSync } from 'node:child_process';
import { realpathSync } from 'node:fs';
import path from 'node:path';
import { CONFIG_FILE_NAME } from '../../../shared/config.mts';
import { misnamedConfigNotes } from '../environment/misnamed-config.mts';
import { GIT_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../shared/messages/troubleshooting.mts';
import { holdsCargoWorkspace } from '../../projects/discovery/cargo/cargo-manifest.mts';
import { declaresGradleComposite } from '../../projects/discovery/jvm-builds.mts';
import { chainOf } from '../../../shared/traversal.mts';
import { detectedPreset } from './preset-detection.mts';
import { markerFilesIn } from './project-markers.mts';
import { uvWorkspaceOf } from './uv-workspace.mts';
import { fieldOf, optionalText } from '../../../shared/values/readers.mts';

const PROJECT_MARKERS = ['package.json', CONFIG_FILE_NAME];

export type ProjectRootOptions = {
  readonly noProjectAdvice?: ((repositoryRoot: string) => string | undefined) | undefined;
};

export function resolveProjectRoot(
  cwd: string = process.cwd(),
  { noProjectAdvice }: ProjectRootOptions = {},
): string {
  const current = realpathSync(cwd);
  const repositoryRoot = repositoryRootOf(current);
  const directories = chainOf(current, (directory: string) => {
    const parent = path.dirname(directory);
    return directory === repositoryRoot || directory === parent ? undefined : parent;
  });
  const projectRoot =
    directories.find(
      (directory: string) =>
        markerFilesIn(directory, PROJECT_MARKERS).length > 0 ||
        uvWorkspaceOf(directory) !== undefined,
    ) ?? directories.find(declaresBuildWorkspace);
  if (projectRoot !== undefined) {
    return projectRoot;
  }
  throw troubleshootingError(
    noProjectMessage(current, repositoryRoot, noProjectAdvice?.(repositoryRoot)),
    TROUBLESHOOTING_ANCHORS.noProjectFound,
  );
}

/** A workspace of builds needs no config, since its members say which preset they get. */
function declaresBuildWorkspace(directory: string): boolean {
  return holdsCargoWorkspace(directory) || declaresGradleComposite(directory);
}

function repositoryRootOf(directory: string): string {
  try {
    return realpathSync(
      execFileSync('git', ['rev-parse', '--show-toplevel'], {
        cwd: directory,
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
        timeout: GIT_TIMEOUT_MS,
      }).trim(),
    );
  } catch (error) {
    const gitOutput = (optionalText(fieldOf(error, 'stderr')) ?? '').trim();
    const gitSaid = gitOutput === '' ? '' : `\ngit said:\n${gitOutput}`;
    throw troubleshootingError(
      `${directory} is not inside a Git repository that git can read (or git is not installed). ` +
        `nitpicker compares your changes with their merge base, so run it inside a Git checkout.${gitSaid}`,
      TROUBLESHOOTING_ANCHORS.notAGitRepository,
      { cause: error },
    );
  }
}

function noProjectMessage(
  current: string,
  repositoryRoot: string,
  suggestion: string | undefined,
): string {
  const where =
    current === repositoryRoot
      ? `in the repository root ${current}`
      : `between ${current} and repository root ${repositoryRoot}`;
  const detected = detectedPreset(current);
  if (suggestion !== undefined && detected === undefined) {
    return `No package.json or ${CONFIG_FILE_NAME} found ${where}. ${suggestion}`;
  }
  const advice =
    detected === undefined
      ? `For a Java, Kotlin, Python or Go project, create ${CONFIG_FILE_NAME} with its preset, for example {"preset": "java"}.`
      : `The current folder has ${detected.file}: create ${CONFIG_FILE_NAME} with {"preset": "${detected.preset}"} (or run nitpicker init).`;
  const misnamed = misnamedConfigNotes(current).map((note) => ` ${note}`);
  return `No package.json or ${CONFIG_FILE_NAME} found ${where}. ${advice}${misnamed.join('')}`;
}
