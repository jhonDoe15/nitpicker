import { existsSync } from 'node:fs';
import { resolveInside as untypedResolveInside } from '../../../../shared/conventions/read-inside.mts';
import {
  hasForeignOriginHeader as untypedHasForeignOriginHeader,
  hasGeneratorAnnotation as untypedHasGeneratorAnnotation,
  hasGeneratorHeader as untypedHasGeneratorHeader,
  hasGeneratorMarker as untypedHasGeneratorMarker,
  readFileHead as untypedReadFileHead,
} from '../../../../shared/conventions/generated/generator-marker.mts';
import ROOT_RULES from '../../gradle/generated/generated-roots.json' with { type: 'json' };

import { configuredGeneratedDirectories, isConfiguredGenerated } from './generator-configs.mts';

const resolveInside: (root: string, file: string) => string | undefined = untypedResolveInside;
const hasGeneratorAnnotation: (text: string) => boolean = untypedHasGeneratorAnnotation;
const hasForeignOriginHeader: (text: string) => boolean = untypedHasForeignOriginHeader;
const hasGeneratorHeader: (text: string) => boolean = untypedHasGeneratorHeader;
const hasGeneratorMarker: (text: string) => boolean = untypedHasGeneratorMarker;
const readFileHead: (file: string) => string = untypedReadFileHead;

const SOURCE_FILE = /\.(?:java|kt)$/u;
const BUILD_SEGMENT = /(?:^|\/)build(?:\/|$)/u;
const BUILD_OUTPUT = new RegExp(ROOT_RULES.buildOutput, 'u');
const VENDORED_FOLDERS = new Set(['json-shade', 'shaded', 'vendored', 'third_party', 'thirdparty']);
const PACKAGE_ROOTS = new Set(['java', 'kotlin']);

function normalizePath(target: string): string {
  return target.replaceAll('\\', '/').replace(/^\.\//u, '').replace(/\/+$/u, '');
}

function isVendoredFolder(file: string): boolean {
  const folders = file.split('/').slice(0, -1);
  const vendored = folders.findIndex((folder) => VENDORED_FOLDERS.has(folder));
  return vendored !== -1 && !folders.slice(0, vendored).some((folder) => PACKAGE_ROOTS.has(folder));
}

const GENERATED_LOOKING =
  /(?:^|\/)(?:generated|generated-sources|generated-test-sources|gen)\/|(?:^|\/)src\/[^/]+\/generated\//u;

function hasMarkedHead(text: string, file: string): boolean {
  return (
    hasGeneratorHeader(text) ||
    hasGeneratorAnnotation(text) ||
    hasForeignOriginHeader(text) ||
    (GENERATED_LOOKING.test(file) && hasGeneratorMarker(text))
  );
}

export function isUnderAnyRoot(target: string, roots: readonly string[]): boolean {
  const normalized = normalizePath(target);
  return roots.some((root) => {
    const base = normalizePath(root);
    return base !== '' && (normalized === base || normalized.startsWith(`${base}/`));
  });
}

export function isGeneratedJvmRoot(
  projectRoot: string,
  directory: string,
  configured: readonly string[] = configuredGeneratedDirectories(projectRoot),
): boolean {
  const normalized = normalizePath(directory);
  if (normalized === '' || normalized === '.') {
    return false;
  }
  const probe = `${normalized}/${ROOT_RULES.probeFile}`;
  return (
    BUILD_SEGMENT.test(normalized) ||
    BUILD_OUTPUT.test(probe) ||
    isVendoredFolder(probe) ||
    isConfiguredGenerated(projectRoot, probe, configured)
  );
}

function isGeneratedOutputDirectory(
  projectRoot: string,
  target: string,
  configured: readonly string[],
): boolean {
  const normalized = normalizePath(target);
  if (normalized === '' || normalized === '.') {
    return false;
  }
  const probe = `${normalized}/${ROOT_RULES.probeFile}`;
  return BUILD_OUTPUT.test(probe) || isConfiguredGenerated(projectRoot, probe, configured);
}

export function isGeneratedJvmFile(
  projectRoot: string,
  file: string,
  configured: readonly string[],
): boolean {
  if (!SOURCE_FILE.test(file)) {
    return false;
  }
  if (
    BUILD_OUTPUT.test(file) ||
    isVendoredFolder(file) ||
    isConfiguredGenerated(projectRoot, file, configured)
  ) {
    return true;
  }
  const absolute = resolveInside(projectRoot, file);
  return (
    absolute !== undefined && existsSync(absolute) && hasMarkedHead(readFileHead(absolute), file)
  );
}

export function isGeneratedJvm(projectRoot: string, file: string): boolean {
  return isGeneratedJvmFile(projectRoot, file, configuredGeneratedDirectories(projectRoot));
}

export function generatedDirectoryGlobs(projectRoot: string): string[] {
  return configuredGeneratedDirectories(projectRoot).map((prefix) => `${prefix}**`);
}

export function withoutGeneratedSources<Finding extends { readonly path: string }>(
  findings: readonly Finding[],
  projectRoot: string,
): Finding[] {
  const configured = configuredGeneratedDirectories(projectRoot);
  const known = new Map<string, boolean>();
  function generated(file: string): boolean {
    let result = known.get(file);
    if (result === undefined) {
      result =
        isGeneratedJvmFile(projectRoot, file, configured) ||
        (!SOURCE_FILE.test(file) && isGeneratedOutputDirectory(projectRoot, file, configured));
      known.set(file, result);
    }
    return result;
  }
  return findings.filter((finding) => !generated(finding.path));
}
