import type TypeScript from 'typescript';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

const ts = typescriptApi();

function isDocumentation({ kind }: TypeScript.Node): boolean {
  return kind >= ts.SyntaxKind.FirstJSDocNode && kind <= ts.SyntaxKind.LastJSDocNode;
}

function commentsIn(text: string, nodes: readonly TypeScript.Node[]): Map<number, number> {
  const starts = new Set(nodes.map(({ pos }) => pos));
  const ends = new Set(nodes.map(({ end }) => end));
  const markup = nodes.filter(({ kind }) => kind === ts.SyntaxKind.JsxText);
  const ranges = [
    ...[...starts].flatMap((pos) => ts.getLeadingCommentRanges(text, pos) ?? []),
    ...[...ends].flatMap((end) => ts.getTrailingCommentRanges(text, end) ?? []),
  ];
  return new Map(
    ranges
      .filter((range) => !markup.some(({ pos, end }) => range.pos >= pos && range.pos < end))
      .map(({ pos, end }) => [pos, end]),
  );
}

export function commentFree(file: string, text: string): string {
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest);
  const nodes: TypeScript.Node[] = [source];
  for (const node of nodes) {
    appendAll(
      nodes,
      node.getChildren(source).filter((child) => !isDocumentation(child)),
    );
  }
  const comments = commentsIn(text, nodes);
  let code = '';
  let copied = 0;
  for (const [start, end] of [...comments].toSorted(([left], [right]) => left - right)) {
    code += `${text.slice(copied, start)} `;
    copied = end;
  }
  return code + text.slice(copied);
}
