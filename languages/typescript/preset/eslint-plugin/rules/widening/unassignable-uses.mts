import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { typeServices } from '../security/security-values.mts';
import { ts } from '../typed/typescript-views.mts';

type Context = Readonly<TSESLint.RuleContext<string, []>>;

export function isNeededByUse(context: Context, declarator: TSESTree.VariableDeclarator): boolean {
  const services = typeServices(context);
  const value = declarator.init;
  if (services === undefined || value === null) {
    return false;
  }
  const checker = services.program.getTypeChecker();
  const inferred = services.getTypeAtLocation(value);
  return context.sourceCode
    .getDeclaredVariables(declarator)
    .flatMap((variable) => variable.references)
    .filter(
      (reference) =>
        reference.identifier.type === AST_NODE_TYPES.Identifier && reference.init !== true,
    )
    .map((reference) => services.esTreeNodeToTSNodeMap.get(reference.identifier))
    .filter(ts.isIdentifier)
    .some((use) => {
      const expected = checker.getContextualType(use);
      return expected !== undefined && !checker.isTypeAssignableTo(inferred, expected);
    });
}
