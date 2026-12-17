import { existsSync } from 'node:fs';
import { resolveInside } from '../../../../shared/conventions/read-inside.mts';
import {
  hasForeignOriginHeader,
  hasGeneratorHeader,
  hasGeneratorMarker,
  readFileHead,
} from '../../../../shared/conventions/generated/generator-marker.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { listedNames } from '../typed/java-values.mts';
import { configuredGeneratedDirectories } from './generator-configs.mts';

export type FloodFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity?: string;
  readonly message?: string | undefined;
  readonly classification?: string;
};

export type FloodSummary = {
  readonly tool: string;
  readonly rule: string;
  readonly path: string;
  readonly identity: string;
  readonly message: string;
  readonly classification: string;
};

type FloodBucket<Finding extends FloodFinding> = {
  readonly prefix: string;
  readonly sourceRoot: string | undefined;
  readonly tool: string;
  readonly rule: string;
  readonly findings: Finding[];
  readonly files: Set<string>;
};

type BucketTag = {
  readonly key: string;
  readonly prefix: string;
  readonly sourceRoot: string | undefined;
};

type FloodContext = {
  readonly projectRoot: string | undefined;
  readonly configured: readonly string[];
  readonly contentCache: Map<string, boolean>;
};

const MIN_FLOOD_FILES = 5;
const MIN_FLOOD_PER_FILE = 100;
const MAX_NAMED_FILES = 5;
const TOOL_ERROR = 'tool-error';
const ENFORCEABLE = 'enforceable';
const ADVICE_SUFFIX = 'in nitpicker.config.json, or narrow the rule.';
const GENERATED_OUTPUT_PREFIX =
  /^((?:.*?\/)?(?:build\/generated|target\/generated-(?:test-)?sources|(?:build|target)\/delombok))\//u;
const BUILD_DIR_PREFIX = /^((?:.*?\/)?build)\//u;
const GENERATED_DIR_PREFIX =
  /^((?:.*?\/)?(?:generated|generated-sources|generated-test-sources|generated-code|__generated__))\//u;
const ANY_GENERATED_ANNOTATION =
  /^[ \t]*@(?:(?:javax|jakarta)\.annotation\.(?:processing\.)?)?Generated\b/mu;
const BARE_SOURCE_ROOT = /^(?:.*\/)?src(?:\/(?:main|test)(?:\/(?:java|kotlin))?)?$/u;
const JVM_SOURCE = /\.(?:java|kt)$/u;
const SKIPPED_PROJECT_DIRS = new Set(['.git', '.gradle', 'build', 'target', 'node_modules', 'out']);

function normalizePath(findingPath: string): string {
  return findingPath.replaceAll('\\', '/').replace(/^\.\//u, '');
}

function generatedTreePrefix(
  normalized: string,
  configured: readonly string[],
): string | undefined {
  const matchedConfig = configured.find((prefix) => normalized.startsWith(prefix));
  if (matchedConfig !== undefined) {
    return matchedConfig.replace(/\/+$/u, '');
  }
  const buildPrefix =
    !normalized.startsWith('src/') && !normalized.includes('/src/')
      ? BUILD_DIR_PREFIX.exec(normalized)?.[1]
      : undefined;
  return (
    GENERATED_OUTPUT_PREFIX.exec(normalized)?.[1] ??
    buildPrefix ??
    GENERATED_DIR_PREFIX.exec(normalized)?.[1]
  );
}

function modulePrefixOf(normalized: string): string | undefined {
  const srcIndex = normalized.indexOf('/src/');
  if (srcIndex > 0) {
    return normalized.slice(0, srcIndex);
  }
  const slashIndex = normalized.indexOf('/');
  return slashIndex > 0 ? normalized.slice(0, slashIndex) : undefined;
}

function hasGeneratedContent(file: string, context: FloodContext): boolean {
  const { projectRoot, contentCache } = context;
  if (projectRoot === undefined) {
    return false;
  }
  const cached = contentCache.get(file);
  if (cached !== undefined) {
    return cached;
  }
  const absolute = resolveInside(projectRoot, file);
  const head = absolute !== undefined && existsSync(absolute) ? readFileHead(absolute) : undefined;
  const result =
    head !== undefined &&
    (hasGeneratorHeader(head) ||
      ANY_GENERATED_ANNOTATION.test(head) ||
      hasGeneratorMarker(head) ||
      hasForeignOriginHeader(head));
  contentCache.set(file, result);
  return result;
}

function tagOf(prefix: string, finding: FloodFinding, sourceRoot: string | undefined): BucketTag {
  return { key: `${prefix}\0${finding.tool}\0${finding.rule}`, prefix, sourceRoot };
}

function bucketTagOf(finding: FloodFinding, context: FloodContext): BucketTag | undefined {
  if (finding.classification === TOOL_ERROR) {
    return undefined;
  }
  const normalized = normalizePath(finding.path);
  const treePrefix = generatedTreePrefix(normalized, context.configured);
  if (treePrefix !== undefined) {
    return tagOf(treePrefix, finding, undefined);
  }
  const modulePrefix = modulePrefixOf(normalized);
  return modulePrefix === undefined || !hasGeneratedContent(normalized, context)
    ? undefined
    : tagOf(modulePrefix, finding, context.projectRoot);
}

function isFloodBucket<Finding extends FloodFinding>(bucket: FloodBucket<Finding>): boolean {
  const fileCount = bucket.files.size;
  return fileCount >= MIN_FLOOD_FILES && bucket.findings.length >= fileCount * MIN_FLOOD_PER_FILE;
}

function classificationOf(findings: readonly FloodFinding[]): string {
  return findings.some((finding) => finding.classification === ENFORCEABLE)
    ? ENFORCEABLE
    : (findings[0]?.classification ?? ENFORCEABLE);
}

function commonDirectoryOf(files: readonly string[]): string {
  return files
    .map((file) => file.split('/').slice(0, -1))
    .reduce((prefix, parts) => {
      const mismatch = prefix.findIndex((segment, index) => parts[index] !== segment);
      return mismatch === -1 ? prefix : prefix.slice(0, mismatch);
    })
    .join('/');
}

function isBroadPrefix(prefix: string, projectSources: readonly string[]): boolean {
  if (prefix === '' || BARE_SOURCE_ROOT.test(prefix)) {
    return true;
  }
  const underPrefix = projectSources.filter((file) => file.startsWith(`${prefix}/`)).length;
  return underPrefix * 2 > projectSources.length;
}

function directorySummary(bucket: FloodBucket<FloodFinding>, target: string): FloodSummary {
  const count = bucket.findings.length;
  const fileCount = bucket.files.size;
  const average = Math.round(count / fileCount);
  return {
    tool: bucket.tool,
    rule: bucket.rule,
    path: target,
    identity: `generated-flood:${target}:${bucket.tool}:${bucket.rule}`,
    message:
      `${target} has ${String(count)} ${bucket.rule} findings across ${String(fileCount)} files ` +
      `(${String(average)}/file) and looks like generated code. ` +
      `Add it to "exclude" or "generatedFiles" ${ADVICE_SUFFIX}`,
    classification: classificationOf(bucket.findings),
  };
}

function filesSummary(bucket: FloodBucket<FloodFinding>, files: readonly string[]): FloodSummary {
  const count = bucket.findings.length;
  const fileCount = bucket.files.size;
  const average = Math.round(count / fileCount);
  const listed = listedNames(files, MAX_NAMED_FILES);
  return {
    tool: bucket.tool,
    rule: bucket.rule,
    path: String(files[0]),
    identity: `generated-flood:${bucket.prefix}:${bucket.tool}:${bucket.rule}`,
    message:
      `${String(fileCount)} files (${listed}) have ${String(count)} ${bucket.rule} findings ` +
      `(${String(average)}/file) and look like generated code. ` +
      `Add those files to "exclude" or "generatedFiles" ${ADVICE_SUFFIX}`,
    classification: classificationOf(bucket.findings),
  };
}

function summaryFindingOf(
  bucket: FloodBucket<FloodFinding>,
  projectSources: (root: string) => readonly string[],
): FloodSummary {
  if (bucket.sourceRoot === undefined) {
    return directorySummary(bucket, bucket.prefix);
  }
  const sources = projectSources(bucket.sourceRoot);
  const sortedFiles = [...bucket.files].toSorted();
  const target = isBroadPrefix(bucket.prefix, sources)
    ? commonDirectoryOf(sortedFiles)
    : bucket.prefix;
  return isBroadPrefix(target, sources)
    ? filesSummary(bucket, sortedFiles)
    : directorySummary(bucket, target);
}

function lazyProjectSources(): (root: string) => readonly string[] {
  let loaded: readonly string[] | undefined;
  return (projectRoot) => {
    loaded ??= projectFilePaths(projectRoot, {
      skipDirectory: (_, entry) => SKIPPED_PROJECT_DIRS.has(entry.name),
      keepFile: (file) => JVM_SOURCE.test(file),
    });
    return loaded;
  };
}

function floodContext(projectRoot: string | undefined): FloodContext {
  return {
    projectRoot,
    configured: projectRoot === undefined ? [] : configuredGeneratedDirectories(projectRoot),
    contentCache: new Map<string, boolean>(),
  };
}

function floodedSummaries(
  findings: readonly FloodFinding[],
  context: FloodContext,
): Map<string, FloodSummary> {
  const buckets = new Map<string, FloodBucket<FloodFinding>>();
  for (const finding of findings) {
    const tagged = bucketTagOf(finding, context);
    if (tagged === undefined) {
      continue;
    }
    const bucket = buckets.get(tagged.key) ?? {
      prefix: tagged.prefix,
      sourceRoot: tagged.sourceRoot,
      tool: finding.tool,
      rule: finding.rule,
      findings: [],
      files: new Set<string>(),
    };
    bucket.findings.push(finding);
    bucket.files.add(normalizePath(finding.path));
    buckets.set(tagged.key, bucket);
  }
  const projectSources = lazyProjectSources();
  return new Map(
    [...buckets]
      .filter(([, bucket]) => isFloodBucket(bucket))
      .map(([key, bucket]): [string, FloodSummary] => [
        key,
        summaryFindingOf(bucket, projectSources),
      ]),
  );
}

export function collapseGeneratedFloods<Finding extends FloodFinding>(
  findings: readonly Finding[],
  projectRoot?: string,
): (Finding | FloodSummary)[] {
  const context = floodContext(projectRoot);
  const summaries = floodedSummaries(findings, context);
  if (summaries.size === 0) {
    return [...findings];
  }
  const emitted = new Set<string>();
  const collapsed: (Finding | FloodSummary)[] = [];
  for (const finding of findings) {
    const tagged = bucketTagOf(finding, context);
    const summary = tagged === undefined ? undefined : summaries.get(tagged.key);
    if (tagged === undefined || summary === undefined) {
      collapsed.push(finding);
    } else if (!emitted.has(tagged.key)) {
      emitted.add(tagged.key);
      collapsed.push(summary);
    }
  }
  return collapsed;
}
