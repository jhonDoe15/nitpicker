import { existsSync, readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { pathInside } from '../../../../shared/filesystem.mts';
import { RULE_IDS } from '../../../../shared/policy.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { answeredByEngine } from '../../builds/jar-annotations/engine/engine-annotations.mts';
import { javaDocComments } from './java-doc-comments.mts';
import { kotlinDocComments } from './kotlin-doc-comments.mts';
import { fieldOf, fieldsOf, listOf, textsOf } from '../../../../shared/values/readers.mts';

type DocCommentRequest = {
  readonly projectRoot: string;
  readonly manifest: unknown;
  readonly kotlin: boolean;
  readonly read?: DocCommentsRead | undefined;
};

export const DOC_COMMENT_TOOL = 'facts';
const JAVA_FILE = '.java';
const KOTLIN_FILE = '.kt';

function sourceFilesUnder(directory: string, extensions: readonly string[]): string[] {
  if (!existsSync(directory)) {
    return [];
  }
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && extensions.includes(path.extname(entry.name)))
    .map((entry) => path.join(entry.parentPath, entry.name));
}

function mainSourceFiles({ projectRoot, manifest, kotlin }: DocCommentRequest): string[] {
  const roots = [
    ...textsOf(fieldOf(manifest, 'sourceRoots')),
    ...(kotlin ? textsOf(fieldOf(manifest, 'kotlinSourceRoots')) : []),
  ];
  const extensions = kotlin ? [JAVA_FILE, KOTLIN_FILE] : [JAVA_FILE];
  const files = roots.flatMap((sourceRoot) => {
    const directory = pathInside(projectRoot, sourceRoot);
    return directory === undefined ? [] : sourceFilesUnder(directory, extensions);
  });
  return [...new Set(files)].sort();
}

function docCommentsIn(absolute: string, answered: ReadonlyMap<string, unknown>): unknown {
  if (path.extname(absolute) === KOTLIN_FILE) {
    return kotlinDocComments(readFileSync(absolute, 'utf8'));
  }
  return answered.get(absolute) ?? javaDocComments(readFileSync(absolute, 'utf8'));
}

export function javaDocCommentsByEngine(files: readonly string[]): ReadonlyMap<string, unknown> {
  const items = files.filter((file) => file.endsWith(JAVA_FILE));
  const request = { command: 'java-doc-comments', flag: '--files', items };
  return answeredByEngine({ ...request, unread: 'the doc comments' });
}

export type DocCommentsRead = () => ReadonlyMap<string, unknown>;

export function docCommentsOnce(
  projectRoot: string,
  { modules, kotlin }: { modules: readonly { readonly manifest: unknown }[]; kotlin: boolean },
): DocCommentsRead {
  let read: ReadonlyMap<string, unknown> | undefined;
  return () => {
    read ??= javaDocCommentsByEngine(
      modules.flatMap(({ manifest }) => mainSourceFiles({ projectRoot, manifest, kotlin })),
    );
    return read;
  };
}

export function readDocCommentFindings(
  request: DocCommentRequest,
): ReturnType<typeof sharedFactFindings> {
  const { projectRoot, kotlin } = request;
  const files = mainSourceFiles(request);
  const answered = request.read?.() ?? javaDocCommentsByEngine(files);
  const docComments = files.flatMap((absolute) => {
    const file = path.relative(projectRoot, absolute).replaceAll('\\', '/');
    return listOf(docCommentsIn(absolute, answered)).map((comment) => ({
      file,
      ...fieldsOf(comment),
    }));
  });
  return sharedFactFindings(
    { docComments },
    {
      language: kotlin ? 'kotlin' : 'java',
      analyzerName: DOC_COMMENT_TOOL,
      rules: [fieldOf(RULE_IDS, 'docCommentContent')],
    },
  );
}
