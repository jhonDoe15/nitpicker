import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { typeServices } from '../security/security-values.mts';

type Context = Readonly<TSESLint.RuleContext<string, []>>;

export function isNeededByUse(context: Context, declarator: TSESTree.VariableDeclarator): boolean {
  const services = typeServices(context);
  const value = declarator.init;
  if (services === undefined || value === null) {
    return false;
  }
  const checker = services.program.getTypeChecker();
  const inferred = services.getTypeAtLocation(value);
  return context.sourceCode.getDeclaredVariables(declarator).some((variable) =>
    variable.references.some((reference) => {
      const identifier = reference.identifier as TSESTree.Node;
      if (identifier.type !== AST_NODE_TYPES.Identifier || reference.init === true) {
        return false;
      }
      const use = services.esTreeNodeToTSNodeMap.get(identifier) as TypeScript.Expression;
      const expected = checker.getContextualType(use);
      return expected !== undefined && !checker.isTypeAssignableTo(inferred, expected);
    }),
  );
}
