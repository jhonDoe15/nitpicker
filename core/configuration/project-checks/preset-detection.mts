import { existsSync } from 'node:fs';
import path from 'node:path';
import { configError as untypedConfigError } from '../../../shared/config.mts';
import { projectFilesUnder as untypedProjectFilesUnder } from '../../../shared/project-files/project-files.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { sourceRoots as defaultSourceRoots } from '../../../languages/typescript/preset/layout.mts';
import { firstJsxFile } from './project-config.mts';
import { PROJECT_MARKERS, markerFilesIn } from './project-markers.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

const { buildLogicFolders: BUILD_LOGIC_FOLDERS, gradleAppliesKotlin } = DESCRIPTORS.java.discovery;

const configError: (message: string) => Error = untypedConfigError;
const projectFilesUnder: (
  root: string,
  options: { skipDirectory: (directory: unknown, entry: { name: string }) => boolean },
) => string[] = untypedProjectFilesUnder;

type Marker = { readonly preset: string; readonly label: string; readonly file: string };

export type DetectedPreset =
  Marker | (Marker & { readonly javaSources: boolean; readonly kotlinSources: boolean });

const SCRIPT_FILE = /\.(?:ts|tsx|mts|cts|js|jsx|mjs|cjs)$/u;
const TYPESCRIPT_OR_JSX_FILE = /\.(?:ts|tsx|mts|cts|jsx)$/u;
const TOOL_CONFIG_FILE =
  /\.(?:config|conf)\.[cm]?[jt]sx?$|^(?:Gruntfile|Gulpfile|gruntfile|gulpfile)\./u;
const KOTLIN_FILE = /\.kt$/u;
const JAVA_FILE = /\.java$/u;
const MINIFIED_FILE = /\.min\.[cm]?js$/u;
const SKIPPED_FOLDERS = new Set(['node_modules', 'build', 'target', 'out']);
const JVM_SKIPPED_FOLDERS = new Set([...SKIPPED_FOLDERS, ...BUILD_LOGIC_FOLDERS]);
const ASSET_FOLDERS = new Set([
  ...SKIPPED_FOLDERS,
  'resources',
  'static',
  'public',
  'assets',
  'webapp',
  'wwwroot',
]);

function codeFiles(
  directory: string,
  skippedFolders: ReadonlySet<string> = SKIPPED_FOLDERS,
): string[] {
  if (!existsSync(directory)) {
    return [];
  }
  return [
    ...projectFilesUnder(directory, {
      skipDirectory: (_absolute, entry) =>
        entry.name.startsWith('.') || skippedFolders.has(entry.name),
    }),
  ].map((file) => path.basename(file));
}

export function detectedPreset(projectRoot: string): DetectedPreset | undefined {
  const marker = PROJECT_MARKERS.flatMap(({ preset, label, files }) =>
    markerFilesIn(projectRoot, files).map((file) => ({ preset, label, file })),
  )[0];
  if (marker?.preset !== 'java') {
    return marker;
  }
  const files = codeFiles(projectRoot, JVM_SKIPPED_FOLDERS);
  const kotlin = files.filter((name) => KOTLIN_FILE.test(name)).length;
  const java = files.filter((name) => JAVA_FILE.test(name)).length;
  const kotlinBuild = kotlin > 0 && (kotlin > java || gradleAppliesKotlin(projectRoot));
  return {
    ...marker,
    preset: kotlinBuild ? 'kotlin' : 'java',
    javaSources: java > 0,
    kotlinSources: kotlin > 0,
  };
}

function projectScripts(config: NitpickerConfig, projectRoot: string): string[] {
  const roots = config.layout?.sourceRoots ?? defaultSourceRoots;
  return roots
    .flatMap((root) => codeFiles(path.join(projectRoot, root), ASSET_FOLDERS))
    .filter((name) => SCRIPT_FILE.test(name) && !MINIFIED_FILE.test(name));
}

export function scriptProjectPreset(
  config: NitpickerConfig,
  projectRoot: string,
): string | undefined {
  const scripts = projectScripts(config, projectRoot);
  const ownedByOtherPreset =
    detectedPreset(projectRoot) !== undefined &&
    !existsSync(path.join(projectRoot, 'package.json'));
  if (scripts.length === 0 || ownedByOtherPreset) {
    return undefined;
  }
  const typed =
    existsSync(path.join(projectRoot, 'tsconfig.json')) ||
    scripts.some((name) => TYPESCRIPT_OR_JSX_FILE.test(name) && !TOOL_CONFIG_FILE.test(name)) ||
    firstJsxFile(config, projectRoot) !== undefined;
  return typed ? 'typescript' : 'javascript';
}

export function hasScriptSources(config: NitpickerConfig, projectRoot: string): boolean {
  return projectScripts(config, projectRoot).length > 0;
}

export function presetToDeclare(
  config: NitpickerConfig,
  projectRoot: string,
): DetectedPreset | undefined {
  return hasScriptSources(config, projectRoot) ? undefined : detectedPreset(projectRoot);
}

export function javascriptPresetHint(
  config: NitpickerConfig,
  projectRoot: string,
): string | undefined {
  if (config.preset !== undefined || scriptProjectPreset(config, projectRoot) !== 'javascript') {
    return undefined;
  }
  return 'no "preset" is set, so the TypeScript preset runs, but these sources are JavaScript (no TypeScript files or tsconfig.json). Add "preset": "javascript" to nitpicker.config.json, or run `nitpicker init`.';
}

export function rejectUndeclaredPreset(config: NitpickerConfig, projectRoot: string): void {
  if (config.preset !== undefined) {
    return;
  }
  const detected = presetToDeclare(config, projectRoot);
  if (detected !== undefined) {
    const roots = config.layout?.sourceRoots ?? defaultSourceRoots;
    throw configError(
      `no "preset" is set, so the TypeScript preset would run, but this is a ${detected.label} project (${detected.file}) with no TypeScript or JavaScript sources under ${roots.join(', ')}. Add "preset": "${detected.preset}" to nitpicker.config.json (create the file if there is none).`,
    );
  }
}
