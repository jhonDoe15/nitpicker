import { readFileSync } from 'node:fs';
import path from 'node:path';
import { blankComments, blankLiterals, pathInside, sourceFilesUnder } from '../java-sources.mts';
import {
  parseSource,
  type DeclaredType,
  type ParsedSource,
  type TypeName,
} from './public-declarations.mts';
import { ownFilesOf } from '../../../builds/paths/module-path.mts';
import { readProjectTexts, testRootsOf, type ProjectText } from '../project-texts.mts';
import type { ReadProject } from '../test-only/test-only-classes.mts';

export type Source = ParsedSource & {
  readonly file: string;
  readonly text: string;
  readonly project: ReadProject;
};
export type Declaration = TypeName & { readonly source: Source; readonly type: DeclaredType };
export type WholeBuild = {
  readonly projectRoot: string;
  readonly projects: readonly ReadProject[];
  readonly declarations: () => readonly Declaration[];
  readonly sources: () => readonly Source[];
  readonly texts: () => readonly ProjectText[];
};

export type Checked = { readonly projects: readonly unknown[]; readonly unseenModules: boolean };
type Placed = { readonly path: string; readonly location: { readonly line: number } };

const JAVA = '.java';
const CODE = [JAVA, '.kt', '.groovy', '.scala'];
const SKIPPED = new Set(['.git', '.gradle', 'node_modules']);
const GENERATED = /^\.\.(?:\/|$)|(?:^|\/)(?:build|target)(?:\/|$)/u;

function codeFilesUnder(folder: string): string[] {
  return sourceFilesUnder(folder, CODE, { skipped: SKIPPED, includeIgnored: true });
}

function relativeTo(projectRoot: string, file: string): string {
  return path.relative(projectRoot, file).replaceAll('\\', '/');
}

function sourcesOf(projectRoot: string, project: ReadProject): Source[] {
  return project.sourceRoots
    .filter((root) => !GENERATED.test(root))
    .flatMap((root) =>
      codeFilesUnder(pathInside(projectRoot, root)).filter(
        ownFilesOf(projectRoot, root, testRootsOf(project)),
      ),
    )
    .filter((file) => file.endsWith(JAVA))
    .map((file) => {
      const text = readFileSync(file, 'utf8');
      return { ...parseSource(text), text, file: relativeTo(projectRoot, file), project };
    });
}

function declarationsOf(sources: readonly Source[]): Declaration[] {
  return sources.flatMap((source) =>
    source.types.map((type) => ({
      className: source.packageName === '' ? type.name : `${source.packageName}.${type.name}`,
      packageName: source.packageName,
      simpleName: type.name,
      source,
      type,
    })),
  );
}

function textsOf(projectRoot: string, projects: readonly ReadProject[]): ProjectText[] {
  const resources = readProjectTexts(
    projectRoot,
    projects.map((project) => ({ ...project, sourceRoots: [], kotlinSourceRoots: [] })),
  ).filter(({ code }) => code === undefined);
  const code = codeFilesUnder(path.resolve(projectRoot)).map((file) => {
    const raw = readFileSync(file, 'utf8');
    return {
      file: relativeTo(projectRoot, file),
      code: blankLiterals(raw),
      named: blankComments(raw),
    };
  });
  return [...resources, ...code];
}

function once<Value>(read: () => Value): () => Value {
  let kept: { readonly value: Value } | undefined;
  return () => {
    kept ??= { value: read() };
    return kept.value;
  };
}

export function wholeBuild(projectRoot: string, projects: readonly ReadProject[]): WholeBuild {
  const sources = once(() => projects.flatMap((project) => sourcesOf(projectRoot, project)));
  return {
    projectRoot,
    projects,
    sources,
    declarations: once(() => declarationsOf(sources())),
    texts: once(() => textsOf(projectRoot, projects)),
  };
}

export function wholeBuildFindings<Finding extends Placed>(
  build: WholeBuild,
  { projects, unseenModules }: Checked,
  judged: (build: WholeBuild) => readonly Finding[],
): Finding[] {
  if (unseenModules || build.projects.length < projects.length) {
    return [];
  }
  return judged(build).toSorted(
    (left, right) =>
      left.path.localeCompare(right.path) || left.location.line - right.location.line,
  );
}
