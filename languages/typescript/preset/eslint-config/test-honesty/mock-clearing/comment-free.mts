import type TypeScript from 'typescript';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';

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
  const comments = new Map<number, number>();
  for (const node of nodes) {
    for (const { pos, end } of commentsAround(text, node)) {
      comments.set(pos, end);
    }
    for (const child of node.getChildren(source)) {
      if (!isDocumentation(child)) {
        nodes.push(child);
      }
    }
  }
  let code = '';
  let copied = 0;
  for (const [start, end] of [...comments].toSorted(([left], [right]) => left - right)) {
    code += `${text.slice(copied, start)} `;
    copied = end;
  }
  return code + text.slice(copied);
}
