import { readFileSync } from 'node:fs';
import path from 'node:path';

import { inModule } from './paths/module-path.mts';
import { reportModuleProjects } from './project-wide.mts';
import { resolveInside } from '../../../shared/conventions/read-inside.mts';
import { fieldOf, listOf, textsOf } from '../../../shared/values/readers.mts';
import { type JavaFinding, callUntyped } from '../adapters/typed/java-values.mts';

type ModuleRoots = Readonly<Record<string, string[]>>;
export type ModuleProject = {
  readonly reportRoot: string;
  readonly qualifier: string;
  readonly filePrefix: string;
  readonly sourceRoots: string[];
  readonly kotlinSourceRoots: string[];
  readonly testSourceRoots: string[];
  readonly kotlinTestSourceRoots: string[];
  readonly resourceRoots: string[];
  readonly published: boolean;
};

const MODULE_ROOT_LISTS = [
  'sourceRoots',
  'testSourceRoots',
  'kotlinSourceRoots',
  'kotlinTestSourceRoots',
];

export function prefixOf(projectRoot: string, moduleDir: string): string {
  return path.relative(projectRoot, moduleDir).replaceAll('\\', '/');
}

export function inModulePath(prefix: string, relativePath: string): string {
  const joined = inModule(prefix, relativePath);
  return joined;
}

function readManifest(moduleDir: string, reportDirectory: string): unknown {
  const manifest = resolveInside(moduleDir, `${reportDirectory}/manifest.json`);
  if (typeof manifest !== 'string') {
    throw new Error(`The Maven report directory ${reportDirectory} is outside ${moduleDir}`);
  }
  return JSON.parse(readFileSync(manifest, 'utf8'));
}

function prefixedRoots(manifest: unknown, list: string, prefix: string): string[] {
  return textsOf(fieldOf(manifest, list)).map((root) => inModulePath(prefix, root));
}

export function moduleReport(
  moduleDir: string,
  reportDirectory: string,
): { readonly reportBase: string; readonly report: unknown } {
  const reportRoot = path.join(moduleDir, reportDirectory);
  const manifest = readManifest(moduleDir, reportDirectory);
  return {
    reportBase: reportRoot,
    report: { modules: [{ key: 'root', path: ':', dir: '', reportRoot, manifest }], manifest },
  };
}

export function mergedRoots(
  projectRoot: string,
  moduleDirs: readonly string[],
  reportDirectory: string,
): ModuleRoots {
  const manifests = moduleDirs.map((moduleDir) => ({
    prefix: prefixOf(projectRoot, moduleDir),
    manifest: readManifest(moduleDir, reportDirectory),
  }));
  return Object.fromEntries(
    MODULE_ROOT_LISTS.map((list) => [
      list,
      manifests.flatMap(({ prefix, manifest }) => prefixedRoots(manifest, list, prefix)),
    ]),
  );
}

export function moduleProject(
  projectRoot: string,
  moduleDir: string,
  { reportDirectory }: { readonly reportDirectory: string },
): ModuleProject {
  return moduleProjectOf(projectRoot, moduleDir, {
    reportDirectory,
    manifest: readManifest(moduleDir, reportDirectory),
  });
}

export function moduleProjectOf(
  projectRoot: string,
  moduleDir: string,
  { reportDirectory, manifest }: { readonly reportDirectory: string; readonly manifest: unknown },
): ModuleProject {
  const prefix = prefixOf(projectRoot, moduleDir);
  return {
    reportRoot: path.join(moduleDir, reportDirectory),
    qualifier: prefix,
    filePrefix: prefix,
    sourceRoots: prefixedRoots(manifest, 'sourceRoots', prefix),
    kotlinSourceRoots: prefixedRoots(manifest, 'kotlinSourceRoots', prefix),
    testSourceRoots: prefixedRoots(manifest, 'testSourceRoots', prefix),
    kotlinTestSourceRoots: prefixedRoots(manifest, 'kotlinTestSourceRoots', prefix),
    resourceRoots: prefixedRoots(manifest, 'resourceRoots', prefix),
    published: fieldOf(manifest, 'published') === true,
  };
}

export function mavenReportProjects(
  projectRoot: string,
  moduleDirs: readonly string[],
  reportDirectory: string,
): readonly unknown[] {
  if (isProjectRoot(projectRoot, moduleDirs)) {
    const { report } = moduleReport(projectRoot, reportDirectory);
    return listOf(callUntyped(reportModuleProjects, fieldOf(report, 'modules'), 'root'));
  }
  return moduleDirs.map((moduleDir) => moduleProject(projectRoot, moduleDir, { reportDirectory }));
}

export function isProjectRoot(projectRoot: string, moduleDirs: readonly string[]): boolean {
  const [only] = moduleDirs;
  return (
    moduleDirs.length === 1 &&
    only !== undefined &&
    path.resolve(only) === path.resolve(projectRoot)
  );
}
