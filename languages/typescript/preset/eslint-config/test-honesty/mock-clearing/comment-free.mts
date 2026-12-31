import type TypeScript from 'typescript';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';

const ts = typescriptApi();

function isDocumentation({ kind }: TypeScript.Node): boolean {
  return kind >= ts.SyntaxKind.FirstJSDocNode && kind <= ts.SyntaxKind.LastJSDocNode;
}

function commentsAround(text: string, { pos, end }: TypeScript.Node): TypeScript.CommentRange[] {
  return [
    ...(ts.getLeadingCommentRanges(text, pos) ?? []),
    ...(ts.getTrailingCommentRanges(text, end) ?? []),
  ];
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
  const comments = new Map(
    nodes.flatMap((node) => commentsAround(text, node)).map(({ pos, end }) => [pos, end]),
  );
  let code = '';
  let copied = 0;
  for (const [start, end] of [...comments].toSorted(([left], [right]) => left - right)) {
    code += `${text.slice(copied, start)} `;
    copied = end;
  }
  return code + text.slice(copied);
}
