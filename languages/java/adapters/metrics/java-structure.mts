import { readFileSync } from 'node:fs';
import path from 'node:path';
import { globMatcher as untypedGlobMatcher } from '../../../../shared/paths/glob.mts';
import {
  methodText,
  readStructureFindings,
  STRUCTURE_TOOL,
} from '../../../../shared/function-reports/structure-report.mts';
import {
  collectFileLimitFindings,
  evaluateFileLimits,
} from '../../../../shared/rules/file-limits.mts';
import { javaFolderDepthFindings } from '../size/folder-depth.mts';
import { withoutForwarderLines } from '../size/forwarders/forwarder-counts.mts';
import { javaLineLengthFindings } from '../size/line-length.mts';
import { javaLineLength } from '../style/java-style.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import { callUntyped, findingsOf, type JavaFinding } from '../typed/java-values.mts';
import { textsOf } from '../../../../shared/values/readers.mts';
import type {
  CodeEntry,
  CodeKind,
  FileLimitOptions,
  MethodEntry,
  ProjectManifest,
} from './java-structure-types.mts';
import type { SourceCache } from '../../../../shared/function-reports/typed/structure-types.mts';
import { pathInside } from '../review-rules/java-sources.mts';
import { ownFilesOf } from '../../builds/paths/module-path.mts';
import { isGeneratedSourcePath } from '../generated/generated-sources.mts';

const globMatcher: (glob: string) => { test(file: string): boolean } = untypedGlobMatcher;

export function readJavaStructureFindings(
  reportRoot: string,
  projectRoot: string,
  reactorRoot = projectRoot,
): JavaFinding[] {
  return findingsOf(
    callUntyped(readStructureFindings, reportRoot, projectRoot, {
      textOf: (sources: SourceCache, root: string, entry: MethodEntry) =>
        javaMethodText(sources, { projectRoot: root, reactorRoot }, entry),
    }),
  );
}

export function javaMethodText(
  sources: SourceCache,
  {
    projectRoot,
    reactorRoot = projectRoot,
  }: { readonly projectRoot: string; readonly reactorRoot?: string },
  entry: MethodEntry,
): string {
  return String(
    callUntyped(methodText, sources, reactorRoot, {
      ...entry,
      file: path.relative(reactorRoot, path.resolve(projectRoot, entry.file)),
    }),
  );
}

const SOURCE_ROOT_KEYS = { source: 'sourceRoots', test: 'testSourceRoots' } as const;
const KOTLIN_ROOT_KEYS = {
  source: 'kotlinSourceRoots',
  test: 'kotlinTestSourceRoots',
} as const;

const JAVA_EXTENSION = '.java';
const OUTSIDE_SOURCES = /^(?:\.\.|build)(?:\/|$)/u;

function rootsOf(manifest: ProjectManifest, kind: CodeKind, kotlin: boolean): string[] {
  return [
    ...(manifest[SOURCE_ROOT_KEYS[kind]] ?? []),
    ...(kotlin ? (manifest[KOTLIN_ROOT_KEYS[kind]] ?? []) : []),
  ]
    .map((root) => path.posix.normalize(root))
    .filter((root) => !OUTSIDE_SOURCES.test(root));
}

function projectCodeFiles(
  projectRoot: string,
  {
    manifest,
    kotlin,
    exclude,
  }: { readonly manifest: ProjectManifest; readonly kotlin: boolean; readonly exclude?: unknown },
): CodeEntry[] {
  const excluders = textsOf(exclude).map((glob) => globMatcher(glob));
  const roots = {
    source: rootsOf(manifest, 'source', kotlin),
    test: rootsOf(manifest, 'test', kotlin),
  };
  return [
    ...codeFiles(projectRoot, {
      roots: roots.source,
      others: roots.test,
      kind: 'source',
      kotlin,
    }),
    ...codeFiles(projectRoot, { roots: roots.test, others: roots.source, kind: 'test', kotlin }),
  ].filter(
    (entry) =>
      !(
        excluders.some((matcher) => matcher.test(entry.path)) ||
        isGeneratedSourcePath(projectRoot, entry.path)
      ),
  );
}

export function readJavaFileLimitFindings(
  projectRoot: string,
  { manifest, kotlin, policy = {} }: FileLimitOptions,
): JavaFinding[] {
  const entries = projectCodeFiles(projectRoot, { manifest, kotlin, exclude: policy.exclude });
  const rootEntries =
    policy.baselineRoot === undefined
      ? entries
      : projectCodeFiles(policy.baselineRoot, { manifest, kotlin, exclude: policy.exclude });
  const options = {
    analyzerName: STRUCTURE_TOOL,
    thresholds: policy.thresholds,
    exceptions: policy.exceptions,
  };
  return [
    ...fileLineFindings(projectRoot, entries, options),
    ...findingsOf(
      callUntyped(collectFileLimitFindings, projectRoot, entries, {
        ...options,
        checks: ['folderFiles'],
      }),
    ),
    ...javaLineLengthFindings(javaFiles(projectRoot, entries), {
      ...options,
      lineLength: Number(callUntyped(javaLineLength, policy.conventions)),
    }),
    ...javaFolderDepthFindings(entries, { ...options, rootEntries }),
  ];
}

function fileLineFindings(
  projectRoot: string,
  entries: readonly CodeEntry[],
  options: object,
): JavaFinding[] {
  const lineOptions = { ...options, checks: ['fileLines'] };
  const counted = findingsOf(
    callUntyped(collectFileLimitFindings, projectRoot, entries, lineOptions),
  );
  const over = new Set(counted.map((finding) => finding.path));
  const recounted = javaFiles(
    projectRoot,
    entries.filter((entry) => over.has(entry.path)),
  ).map((file) => ({ ...file, text: withoutForwarderLines(file.text) }));
  const java = new Set(recounted.map((file) => file.path));
  return [
    ...counted.filter((finding) => !java.has(finding.path)),
    ...findingsOf(callUntyped(evaluateFileLimits, recounted, lineOptions)),
  ];
}

function javaFiles(
  projectRoot: string,
  entries: readonly CodeEntry[],
): (CodeEntry & { readonly text: string })[] {
  return entries
    .filter((entry) => entry.path.endsWith(JAVA_EXTENSION))
    .map((entry) => ({
      ...entry,
      text: readFileSync(pathInside(projectRoot, entry.path), 'utf8'),
    }));
}

function codeFiles(
  projectRoot: string,
  {
    roots,
    others,
    kind,
    kotlin,
  }: {
    readonly roots: readonly string[];
    readonly others: readonly string[];
    readonly kind: CodeKind;
    readonly kotlin: boolean;
  },
): CodeEntry[] {
  const extensions = kotlin ? [JAVA_EXTENSION, '.kt'] : [JAVA_EXTENSION];
  const ownFiles = ownFilesOf(projectRoot, others);
  return [...new Set(roots)].flatMap((root) => {
    const isOwn = ownFiles(root);
    return textsOf(callUntyped(projectFilePaths, path.join(projectRoot, root)))
      .filter((file) => extensions.includes(path.extname(file)))
      .map((file) => ({
        path: path.posix.join(root, file),
        packagePath: path.posix.dirname(file).replace(/^\.$/u, ''),
        kind,
      }))
      .filter((entry) => isOwn(entry.path));
  });
}
