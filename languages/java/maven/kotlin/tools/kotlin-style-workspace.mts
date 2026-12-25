import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { removeQuietly } from '../../../../../shared/values/cleanup/remove-quietly.mts';
import { relativeTo } from '../../paths/module-paths.mts';
import type { StyleFile } from '../../../adapters/kotlin/typed/kotlin-tool-types.mts';
import type { EditorconfigEntry } from '../../../adapters/kotlin/style/editorconfig-mirror.mts';
import type { KotlinModule, KotlinOptions } from '../../typed/kotlin-types.mts';

type WorkspaceRequest = {
  readonly module: Pick<KotlinModule, 'basedir'>;
  readonly options: Pick<KotlinOptions, 'projectRoot' | 'style'>;
  readonly files: readonly string[];
};
type Workspace = { readonly cwd: string; readonly defaultsFile: string | undefined };

const DEFAULTS_FILE = 'ktlint-defaults.editorconfig';
const WORKSPACE = 'workspace';
const ROOT_EDITORCONFIG: EditorconfigEntry = { path: '.editorconfig', text: 'root = true\n' };

function inside(root: string, ...segments: string[]): string {
  const target = path.resolve(root, ...segments);
  if (target !== root && !target.startsWith(`${root}${path.sep}`)) {
    throw new Error(`The style file names ${segments.join('/')}, which is outside the mirror`);
  }
  return target;
}

function copyInto(
  directory: string,
  files: readonly string[],
  module: Pick<KotlinModule, 'basedir'>,
): void {
  for (const file of files) {
    const target = inside(directory, relativeTo(module.basedir, file));
    mkdirSync(path.dirname(target), { recursive: true });
    copyFileSync(file, target);
  }
}

function writeEditorconfigs(workspace: string, style: StyleFile): void {
  for (const entry of style.editorconfigs ?? [ROOT_EDITORCONFIG]) {
    const target = inside(workspace, entry.path);
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, entry.text);
  }
}

function buildWorkspace(root: string, { module, options, files }: WorkspaceRequest): Workspace {
  const workspace = path.join(root, WORKSPACE);
  mkdirSync(workspace, { recursive: true });
  const { style } = options;
  writeEditorconfigs(workspace, style);
  const moduleDirectory = inside(
    workspace,
    style.offset ?? '',
    relativeTo(options.projectRoot, module.basedir),
  );
  mkdirSync(moduleDirectory, { recursive: true });
  copyInto(moduleDirectory, files, module);
  const defaults = path.join(root, DEFAULTS_FILE);
  if (style.ktlintDefaults !== undefined) {
    writeFileSync(defaults, style.ktlintDefaults);
  }
  return {
    cwd: moduleDirectory,
    defaultsFile: style.ktlintDefaults === undefined ? undefined : defaults,
  };
}

export function withStyleWorkspace<Result>(
  request: WorkspaceRequest,
  use: (workspace: Workspace) => Result,
): Result {
  const root = trackTemporaryPath(
    mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-kotlin-style-')),
  );
  try {
    return use(buildWorkspace(root, request));
  } finally {
    removeQuietly(root);
    untrackTemporaryPath(root);
  }
}
