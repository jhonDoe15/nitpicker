import { typescriptApi } from '../../../typed/typescript-program.mts';
import { ancestorsOf, type Report } from '../report-nodes.mts';

const ts = typescriptApi();

export function isAmbientNamespace({ node }: Report): boolean {
  return [node, ...ancestorsOf(node)].some(
    (candidate) =>
      ts.isModuleDeclaration(candidate) &&
      candidate.modifiers?.some((modifier) => modifier.kind === ts.SyntaxKind.DeclareKeyword),
  );
}
