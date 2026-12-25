import { existsSync } from 'node:fs';
import path from 'node:path';
import { posixRelative } from '../../../shared/project-files/tree-walk.mts';
import { CONFIG_FILE_NAME } from '../../../shared/config.mts';
import { presetToDeclare as untypedPresetToDeclare } from '../../configuration/project-checks/preset-detection.mts';
import { parseConfigFile } from '../../configuration/layers/layers.mts';
import { fieldOf, isPlainObject, messageOf } from '../../../shared/values/readers.mts';
import type { PlanContext, PlanProject, ProjectEntry } from '../project-types.mts';
import type { NitpickerConfig, ProjectOverlay } from '../../../shared/values/config-types.mts';
import { readLayeredConfig } from '../../configuration/layers/read-layered.mts';
import { sharedConfigFiles } from '../../configuration/layers/shared-files.mts';
import { isInside as untypedIsInside } from '../discovery/repository-files.mts';
import { containedPath as untypedContainedPath } from '../../../shared/paths/contained-path.mts';
import { derivedSourceRoots } from './layout/derived-roots.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

const { configuredJavaBuildTool } = DESCRIPTORS.java.discovery;

const presetToDeclare: (
  config: NitpickerConfig,
  projectRoot: string,
) => { readonly preset?: string } | undefined = untypedPresetToDeclare;
const containedPath: (
  root: string,
  relative: string,
  options: { readonly outside: (folder: string) => string },
) => string = untypedContainedPath;
const isInside: (directory: string, parent: string) => boolean = untypedIsInside;

const ROOT_REPORT_FOLDER = '_root';

function projectsOf(
  file: string,
  label: string,
): { readonly projects: unknown; readonly unreadable?: true } {
  try {
    return { projects: fieldOf(parseConfigFile(file, label), 'projects') };
  } catch {
    return { projects: undefined, unreadable: true };
  }
}

function rejectNestedProjects(entry: ProjectEntry, root: string): void {
  const file = path.resolve(root, entry.path, CONFIG_FILE_NAME);
  if (!file.startsWith(root + path.sep)) {
    return;
  }
  const label = `${entry.path}/${CONFIG_FILE_NAME}`;
  if (entry.path !== '.' && existsSync(file) && projectsOf(file, label).projects !== undefined) {
    throw new Error(
      `${label} sets "projects", but only the config at the top of the monorepo can list projects`,
    );
  }
}

export function rejectReportFolderClash(entries: readonly ProjectEntry[]): void {
  const paths = entries.map((entry) => entry.path);
  if (paths.includes('.') && paths.some((folder) => folder.split('/')[0] === ROOT_REPORT_FOLDER)) {
    throw new Error(
      `The projects include the repository root and ${ROOT_REPORT_FOLDER}, but the reports of the root ` +
        `project are written to <output>/${ROOT_REPORT_FOLDER}. Rename the ${ROOT_REPORT_FOLDER} folder, ` +
        'or leave the root out of "projects"',
    );
  }
}

function nestedExcludes(entry: ProjectEntry, allPaths: readonly string[]): string[] {
  return allPaths
    .filter((other) => other !== entry.path && isInside(other, entry.path))
    .map((other) => {
      const relative = entry.path === '.' ? other : other.slice(entry.path.length + 1);
      return `${relative}/**`;
    });
}

const DEFAULT_PRESET = 'typescript';
const SCRIPT_PRESETS = new Set([DEFAULT_PRESET, 'javascript']);
export const WEB_SOURCE_FOLDERS = ['src/main/webapp', 'src/main/frontend', 'frontend'];

function companionSettings(
  entry: ProjectEntry,
  { absolute, companion }: { readonly absolute: string; readonly companion: boolean },
): object | undefined {
  const scripted = entry.preset !== undefined && SCRIPT_PRESETS.has(entry.preset);
  if (!companion || !scripted || fieldOf(entry.settings, 'layout') !== undefined) {
    return entry.settings;
  }
  function outside(folder: string): string {
    return `${folder} leaves ${absolute}`;
  }
  const sourceRoots = WEB_SOURCE_FOLDERS.filter((folder) =>
    existsSync(containedPath(absolute, folder, { outside })),
  );
  return sourceRoots.length === 0
    ? entry.settings
    : { ...entry.settings, layout: { sourceRoots, testRoots: sourceRoots } };
}

type OverlayInput = {
  readonly absolute: string;
  readonly root: string;
  readonly excludes: readonly string[];
  readonly companion: boolean;
};

function presetPart(
  { preset, detectedPreset }: ProjectEntry,
  absolute: string,
): Pick<ProjectOverlay, 'preset' | 'declared'> {
  if (preset !== undefined) {
    return { preset, declared: true };
  }
  const detected = detectedPreset ?? presetToDeclare({}, absolute)?.preset;
  return detected === undefined ? {} : { preset: detected };
}

function overlayOf(
  entry: ProjectEntry,
  { absolute, root, excludes, companion }: OverlayInput,
): ProjectOverlay | undefined {
  const settings = companionSettings(entry, { absolute, companion });
  const overlay: ProjectOverlay = {
    ...presetPart(entry, absolute),
    ...(excludes.length === 0 ? {} : { exclude: excludes }),
    ...(entry.path === '.' ? {} : { inherits: posixRelative(absolute, root) }),
    ...(companion ? { companion } : {}),
    ...(entry.later === true ? { repositoryChecks: false as const } : {}),
    ...(settings === undefined ? {} : { settings }),
  };
  return Object.keys(overlay).length === 0 ? undefined : overlay;
}

function sharedFilesOf(absolute: string, repositoryRoot: string): string[] {
  return sharedConfigFiles(absolute, { repositoryRoot }).map(({ file }) =>
    posixRelative(repositoryRoot, file),
  );
}

function loadSettings(
  absolute: string,
  overlay: ProjectOverlay | undefined,
  repositoryRoot: string,
): { readonly config?: NitpickerConfig; readonly configError?: string } {
  try {
    return { config: readLayeredConfig(absolute, { overlay, repositoryRoot }) };
  } catch (error) {
    return {
      configError: messageOf(error),
    };
  }
}

type Loaded = { readonly config?: NitpickerConfig; readonly configError?: string };
type Derived = {
  readonly overlay: ProjectOverlay | undefined;
  readonly loaded: Loaded;
  readonly derivedSourceRoots?: readonly string[];
};

function presetOf(loaded: Loaded, overlay: ProjectOverlay | undefined): string {
  return loaded.config?.preset ?? overlay?.preset ?? DEFAULT_PRESET;
}

const TEST_FOLDERS = new Set(['test', 'tests', '__tests__', 'e2e']);

function isTestPackage(folder: string): boolean {
  return TEST_FOLDERS.has(folder.replace(/\/.*$/u, ''));
}

function rootsToDerive(
  entry: ProjectEntry,
  { absolute, overlay }: { absolute: string; overlay: ProjectOverlay | undefined },
  loaded: Loaded,
): readonly string[] | undefined {
  const unset = loaded.config !== undefined && loaded.config.layout?.sourceRoots === undefined;
  return entry.path !== '.' && unset && SCRIPT_PRESETS.has(presetOf(loaded, overlay))
    ? (derivedSourceRoots(absolute) ?? (isTestPackage(entry.path) ? ['.'] : undefined))
    : undefined;
}

function setsTestRoots(
  declared: Record<string, unknown> | undefined,
  config: NitpickerConfig | undefined,
): boolean {
  return (fieldOf(declared, 'testRoots') ?? config?.layout?.['testRoots']) !== undefined;
}

function withSourceRoots(
  overlay: ProjectOverlay | undefined,
  roots: readonly string[],
  { folder, config }: { folder: string; config: NitpickerConfig | undefined },
): ProjectOverlay {
  const settings = overlay?.settings ?? {};
  const declared = fieldOf(settings, 'layout');
  const declaredLayout = isPlainObject(declared) ? declared : undefined;
  const testPackage = isTestPackage(folder) && !setsTestRoots(declaredLayout, config);
  const layout = testPackage
    ? { ...declaredLayout, sourceRoots: ['.'], testRoots: ['.'] }
    : { ...declaredLayout, sourceRoots: roots };
  return { ...overlay, settings: { ...settings, layout } };
}

function withDerivedRoots(
  entry: ProjectEntry,
  {
    absolute,
    overlay,
    repositoryRoot,
  }: { absolute: string; overlay: ProjectOverlay | undefined; repositoryRoot: string },
  loaded: Loaded,
): Derived {
  const roots = rootsToDerive(entry, { absolute, overlay }, loaded);
  if (roots === undefined) {
    return { overlay, loaded };
  }
  const derived = withSourceRoots(overlay, roots, { folder: entry.path, config: loaded.config });
  return {
    overlay: derived,
    loaded: loadSettings(absolute, derived, repositoryRoot),
    derivedSourceRoots: roots,
  };
}

function rejectOtherBase(
  entry: ProjectEntry,
  config: NitpickerConfig | undefined,
  rootConfig: NitpickerConfig,
): void {
  if (entry.path === '.' || config?.base === undefined || config.base === rootConfig.base) {
    return;
  }
  const root = rootConfig.base === undefined ? 'not set' : `"${rootConfig.base}"`;
  throw new Error(
    `${entry.path}/${CONFIG_FILE_NAME} sets "base": "${config.base}", but a monorepo run compares ` +
      `every project with one base, the one of the root ${CONFIG_FILE_NAME} (${root}) or --base. ` +
      `Remove "base" from ${entry.path}/${CONFIG_FILE_NAME}, or set the same "base" in the root config`,
  );
}

export function describeProject(entry: ProjectEntry, context: PlanContext): PlanProject {
  const { root, repositoryRoot, prefix, rootConfig, allPaths } = context;
  const folder = entry.folder ?? entry.path;
  const located = { ...entry, path: folder };
  rejectNestedProjects(located, root);
  const absolute = folder === '.' ? root : path.join(root, folder);
  const firstOverlay = overlayOf(located, {
    absolute,
    root,
    excludes: nestedExcludes(located, allPaths),
    companion: entry.folder !== undefined,
  });
  const {
    loaded,
    derivedSourceRoots: derived,
    ...planned
  } = withDerivedRoots(
    located,
    { absolute, overlay: firstOverlay, repositoryRoot },
    loadSettings(absolute, firstOverlay, repositoryRoot),
  );
  const { overlay } = planned;
  rejectOtherBase(located, loaded.config, rootConfig);
  return {
    path: entry.path,
    folder,
    absolute,
    repoPath: path.posix.normalize(path.posix.join(prefix, folder)),
    origin: entry.origin,
    overlay,
    ...configuredJavaBuildTool(loaded.config),
    ...plannedSettings(entry, { prefix, absolute, repositoryRoot }, { overlay, loaded, derived }),
  };
}

function plannedSettings(
  entry: ProjectEntry,
  {
    prefix,
    absolute,
    repositoryRoot,
  }: { prefix: string; absolute: string; repositoryRoot: string },
  { overlay, loaded, derived }: Derived & { readonly derived: readonly string[] | undefined },
): Pick<
  PlanProject,
  'preset' | 'toolchainRoot' | 'derivedSourceRoots' | 'sharedFiles' | 'configError'
> {
  return {
    preset: presetOf(loaded, overlay),
    ...(entry.workspace === undefined
      ? {}
      : { toolchainRoot: path.posix.normalize(path.posix.join(prefix, entry.workspace)) }),
    ...(derived === undefined ? {} : { derivedSourceRoots: derived }),
    sharedFiles: loaded.configError === undefined ? sharedFilesOf(absolute, repositoryRoot) : [],
    ...(loaded.configError === undefined ? {} : { configError: loaded.configError }),
  };
}

export function reportFolder(projectPath: string): string {
  if (projectPath === '.') {
    return ROOT_REPORT_FOLDER;
  }
  return projectPath.startsWith('.@')
    ? `${ROOT_REPORT_FOLDER}${projectPath.slice(1)}`
    : projectPath;
}
