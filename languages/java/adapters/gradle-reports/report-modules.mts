import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { firstProjectFile, resolveInside } from '../../../../shared/conventions/read-inside.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { readReportWithEngine } from '../../builds/checkstyle/checkstyle-xml.mts';
import {
  KOTLIN_EXCLUDED_FILES,
  MANIFEST_LISTS,
  javaManifestOf,
  type JavaManifest,
  type ModuleReport,
} from '../../builds/typed/java-manifest.mts';
import type { JavaFinding } from '../typed/java-values.mts';
import { includedSourceBuilds } from '../../catalog/discovery/included-builds.mts';
import { markTasksNotRun } from './failed-task-reports.mts';
import { jsonFile } from '../../../../shared/values/json/json-file.mts';

type SkippedModule = { readonly path: string; readonly dir: string };
type FailedModules = {
  readonly projects: ReadonlySet<string>;
  readonly tasks?: ReadonlyMap<string, readonly string[]>;
};
type ReportModules = {
  readonly modules: ModuleReport[];
  readonly manifest: JavaManifest;
  readonly skipped: SkippedModule[];
};

const MODULES_FILE = 'modules.json';
const NOT_AFFECTED_FILE = 'not-affected.json';
const MANIFEST_FILE = 'manifest.json';
const JACOCO_FILE = 'jacoco.xml';
const MAIN_CLASSES_FILE = 'jdeps-classes.txt';
const CHECKSTYLE_FILE = 'checkstyle.xml';
const SOURCE_EXTENSIONS = ['.java', '.kt'];
const MODULE_IDENTITY_SEPARATOR = '@';
const ROOT_MODULE = 'root';
const KOTLIN_PLUGINS =
  'org.jetbrains.kotlin.jvm, org.jetbrains.kotlin.multiplatform or org.jetbrains.kotlin.android';
const EMPTY_JACOCO_REPORT = '<report name="no main classes"></report>';
const ROOT_LISTS = MANIFEST_LISTS.filter((list) => list !== KOTLIN_EXCLUDED_FILES);
const MERGED_LISTS = [...ROOT_LISTS, 'springClasspath'];

function moduleLabel(module: unknown): string {
  const projectPath = textOf(fieldOf(module, 'path'));
  const dir = fieldOf(module, 'dir');
  return dir === '' ? `project ${projectPath}` : `project ${projectPath} (${textOf(dir)})`;
}

function listIn({ manifest }: Pick<ModuleReport, 'manifest'>, list: string): string[] {
  return textsOf(manifest[list]);
}

function flagged(modules: readonly ModuleReport[], flag: string): boolean {
  return modules.some(({ manifest }) => manifest[flag] === true);
}

export function mergeManifests(modules: readonly ModuleReport[]): JavaManifest {
  const declared = MERGED_LISTS.filter((list) =>
    modules.some(({ manifest }) => Array.isArray(manifest[list])),
  );
  return {
    ...Object.fromEntries(
      declared.map((list) => [
        list,
        [...new Set(modules.flatMap((module) => listIn(module, list)))],
      ]),
    ),
    [KOTLIN_EXCLUDED_FILES]: modules.flatMap((module) => listIn(module, KOTLIN_EXCLUDED_FILES)),
    spring: flagged(modules, 'spring'),
    kotlin: flagged(modules, 'kotlin'),
  };
}

type ReportFiles = Pick<ModuleReport, 'reportRoot' | 'manifest'>;

export function withModuleIdentity(
  findings: JavaFinding[],
  { key, path: modulePath }: ModuleReport,
): JavaFinding[] {
  return key === ROOT_MODULE
    ? findings
    : findings.map((finding) =>
        finding.path === '.'
          ? {
              ...finding,
              identity: `${textOf(finding.identity)}${MODULE_IDENTITY_SEPARATOR}${modulePath}`,
            }
          : finding,
      );
}

export function withoutExcludedFiles(
  findings: readonly JavaFinding[],
  modules: readonly Pick<ModuleReport, 'manifest'>[],
): readonly JavaFinding[] {
  const excluded = new Set(modules.flatMap((module) => listIn(module, KOTLIN_EXCLUDED_FILES)));
  return excluded.size === 0 ? findings : findings.filter(({ path: file }) => !excluded.has(file));
}

function readModule(reportBase: string, entry: unknown): ModuleReport | undefined {
  const key = textOf(fieldOf(entry, 'key'));
  const reportRoot = resolveInside(reportBase, key);
  const manifestFile = firstProjectFile(reportBase, [path.join(key, MANIFEST_FILE)]);
  if (reportRoot === undefined || typeof manifestFile !== 'string') {
    return undefined;
  }
  return {
    key,
    path: textOf(fieldOf(entry, 'path')),
    dir: textOf(fieldOf(entry, 'dir')),
    reportRoot,
    manifest: javaManifestOf(jsonFile(path.join(reportBase, manifestFile))),
  };
}

function includedBuildsHint(projectRoot: string | undefined): string {
  const builds = projectRoot === undefined ? [] : includedSourceBuilds(projectRoot);
  if (builds.length === 0) {
    return '';
  }
  const listed = builds.map((build) => `"${build}"`).join(', ');
  return (
    `. The build includes the builds ${builds.join(', ')}, which hold the code: gate each as a project ` +
    `of its own with "projects": [${listed}] in nitpicker.config.json`
  );
}

function listedModules(reportBase: string, preset: string, projectRoot?: string): unknown[] {
  const listFile = path.join(reportBase, MODULES_FILE);
  const listed = existsSync(listFile) ? listOf(jsonFile(listFile)) : [];
  if (listed.length === 0) {
    const plugin = preset === 'kotlin' ? KOTLIN_PLUGINS : 'java';
    throw new Error(
      `The ${preset} preset found no Gradle project that applies the ${plugin} plugin` +
        includedBuildsHint(projectRoot),
    );
  }
  return listed.toSorted((left, right) =>
    textOf(fieldOf(left, 'key')).localeCompare(textOf(fieldOf(right, 'key'))),
  );
}

export function readReportModules(
  reportBase: string,
  preset: string,
  projectRoot?: string,
): ReportModules {
  const modules = listedModules(reportBase, preset, projectRoot).map((entry) => {
    const module = readModule(reportBase, entry);
    if (module === undefined) {
      throw new Error(
        `The ${preset} preset found no Gradle reports for ${moduleLabel(entry)}: its nitpickerJava task did not run`,
      );
    }
    return module;
  });
  return { modules, manifest: mergeManifests(modules), skipped: [] };
}

export function readFinishedModules(
  reportBase: string,
  preset: string,
  failed: FailedModules,
): ReportModules {
  const { projects, tasks = new Map<string, readonly string[]>() } = failed;
  const modules: ModuleReport[] = [];
  const skipped: SkippedModule[] = [];
  for (const entry of listedModules(reportBase, preset)) {
    const projectPath = textOf(fieldOf(entry, 'path'));
    const module = projects.has(projectPath) ? undefined : readModule(reportBase, entry);
    if (module === undefined) {
      skipped.push({ path: projectPath, dir: textOf(fieldOf(entry, 'dir')) });
    } else {
      markTasksNotRun(module.reportRoot, tasks.get(projectPath) ?? []);
      modules.push(module);
    }
  }
  return { modules, manifest: mergeManifests(modules), skipped };
}

function hasMainClasses(reportRoot: string): boolean {
  const file = path.join(reportRoot, MAIN_CLASSES_FILE);
  return existsSync(file) && readFileSync(file, 'utf8').trim() !== '';
}

export function readModuleJacoco(module: ReportFiles, preset: string): string | undefined {
  const file = path.join(module.reportRoot, JACOCO_FILE);
  if (existsSync(file)) {
    return readFileSync(file, 'utf8');
  }
  if (module.manifest['kotlinSourceModule'] === true) {
    return undefined;
  }
  if (!hasMainClasses(module.reportRoot)) {
    return EMPTY_JACOCO_REPORT;
  }
  throw new Error(`The ${preset} preset found no JaCoCo report for ${moduleLabel(module)}`);
}

function holdsSourceFiles(directory: string, extensions: readonly string[]): boolean {
  return (
    existsSync(directory) &&
    readdirSync(directory, { recursive: true, encoding: 'utf8' }).some((name) =>
      extensions.some((extension) => name.endsWith(extension)),
    )
  );
}

function hasSourceFiles(
  projectRoot: string,
  roots: readonly string[],
  extensions: readonly string[],
): boolean {
  return roots
    .map((root) => path.resolve(projectRoot, root))
    .some((directory) => holdsSourceFiles(directory, extensions));
}

export function isEmptyModule(projectRoot: string, module: ReportFiles): boolean {
  const roots = ROOT_LISTS.flatMap((list) => listIn(module, list));
  return !(
    hasMainClasses(module.reportRoot) || hasSourceFiles(projectRoot, roots, SOURCE_EXTENSIONS)
  );
}

export function readMainCheckstyle(
  projectRoot: string,
  module: ReportFiles,
  preset: string,
): string | undefined {
  const file = path.join(module.reportRoot, CHECKSTYLE_FILE);
  if (existsSync(file)) {
    return readReportWithEngine(module.reportRoot, CHECKSTYLE_FILE);
  }
  if (!hasSourceFiles(projectRoot, listIn(module, 'sourceRoots'), ['.java'])) {
    return undefined;
  }
  throw new Error(`The ${preset} preset found no Checkstyle report for ${moduleLabel(module)}`);
}

export function readNotAffected(reportBase: string): readonly unknown[] {
  const file = path.join(reportBase, NOT_AFFECTED_FILE);
  return existsSync(file) ? listOf(jsonFile(file)) : [];
}
