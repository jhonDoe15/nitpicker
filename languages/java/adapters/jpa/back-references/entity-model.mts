import { readFileSync } from 'node:fs';
import { lineAt } from '../../../../../shared/conventions/lines.mts';
import { blankComments, pathInside, sourceFilesUnder } from '../../review-rules/java-sources.mts';
import { declarationsIn } from '../fetches/java/java-entities.mts';
import type { Declaration } from '../fetches/fetch-types.mts';

const ARGUMENTS = String.raw`(?:\s*\((?:[^()]|\([^()]*\))*\))?`;
const RELATION = new RegExp(
  [
    String.raw`@\s*(?:[\w.]*\.)?(ManyToOne|OneToOne|OneToMany|ManyToMany)\b(${ARGUMENTS})`,
    String.raw`(?:\s*@\s*[\w.]+(?![\w.])${ARGUMENTS})*`,
    String.raw`(?:\s*\b(?:private|protected|public|final|transient)\b)*`,
    String.raw`\s*([\w.]+(?:\s*<[^;=()]*>)?)\s+(\w+)\s*[;=]`,
  ].join(''),
  'gu',
);
const ELEMENT = /(\w+)\s*(?:>\s*)*$/u;

export type EntityRelation = {
  readonly file: string;
  readonly owner: string;
  readonly annotation: string;
  readonly settings: string;
  readonly element: string;
  readonly field: string;
  readonly first: number;
  readonly last: number;
};

export type ProjectSource = {
  readonly file: string;
  readonly text: string;
  readonly declarations: readonly Declaration[];
};

export type EntityModel = {
  readonly sources: readonly ProjectSource[];
  readonly relations: readonly EntityRelation[];
};

function relationsIn({ file, text, declarations }: ProjectSource): EntityRelation[] {
  return [...text.matchAll(RELATION)].map((match) => {
    const [whole, annotation = '', settings = '', type = '', field = ''] = match;
    const owner = declarations
      .filter(({ open, close }) => open < match.index && match.index < close)
      .at(-1);
    return {
      file,
      owner: owner?.name ?? '',
      annotation,
      settings,
      element: ELEMENT.exec(type)?.[1] ?? '',
      field,
      first: lineAt(text, match.index),
      last: lineAt(text, match.index + whole.length),
    };
  });
}

export function modelFiles(projectRoot: string, sourceRoots: readonly string[]): string[] {
  return [...new Set(sourceRoots)].flatMap((root) =>
    sourceFilesUnder(pathInside(projectRoot, root), ['.java', '.kt']),
  );
}

export function entityModel(projectRoot: string, sourceRoots: readonly string[]): EntityModel {
  const sources = modelFiles(projectRoot, sourceRoots).map((file) => ({
    file,
    text: blankComments(readFileSync(file, 'utf8')),
    declarations: file.endsWith('.java') ? declarationsIn(file) : [],
  }));
  return { sources, relations: sources.flatMap(relationsIn) };
}
