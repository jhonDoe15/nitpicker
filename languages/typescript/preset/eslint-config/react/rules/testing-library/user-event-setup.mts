import type { Rule } from 'eslint';
import { ruleNamed } from '../../../typed/rule-views.mts';
import { policyPlugin } from '../../../registry/policy-plugins.mts';

const testingLibrary = policyPlugin('eslint-plugin-testing-library');

type Node = MemberExpression['object'];
type Program = Parameters<NonNullable<Rule.RuleListener['Program']>>[0];
type CallExpression = Parameters<NonNullable<Rule.RuleListener['CallExpression']>>[0];
type ImportDeclaration = Extract<Program['body'][number], { type: 'ImportDeclaration' }>;
type MemberExpression = Extract<CallExpression['callee'], { type: 'MemberExpression' }>;

type Locals = { readonly named: string | undefined; readonly namespace: string | undefined };

const USER_EVENT_MODULE = '@testing-library/user-event';

function isUserEventImport(statement: Program['body'][number]): statement is ImportDeclaration {
  return statement.type === 'ImportDeclaration' && statement.source.value === USER_EVENT_MODULE;
}

function userEventImports(program: Program): ImportDeclaration[] {
  return program.body.filter(isUserEventImport);
}

function namedUserEvent(declaration: ImportDeclaration): string | undefined {
  return declaration.specifiers.find(
    (specifier) =>
      specifier.type === 'ImportSpecifier' &&
      specifier.imported.type === 'Identifier' &&
      specifier.imported.name === 'userEvent',
  )?.local.name;
}

function namespaceUserEvent(declaration: ImportDeclaration): string | undefined {
  return declaration.specifiers.find(({ type }) => type === 'ImportNamespaceSpecifier')?.local.name;
}

const namespaceMembers = new Set(['userEvent', 'default']);

function propertyName(property: MemberExpression['property']): string | undefined {
  return property.type === 'Identifier' ? property.name : undefined;
}

function isUserEventReceiver(node: Node, locals: Locals): boolean {
  if (node.type === 'Identifier') {
    return node.name === locals.named;
  }
  return (
    node.type === 'MemberExpression' &&
    !node.computed &&
    node.object.type === 'Identifier' &&
    node.object.name === locals.namespace &&
    namespaceMembers.has(String(propertyName(node.property)))
  );
}

function directCall(node: CallExpression, locals: Locals): MemberExpression | undefined {
  const { callee } = node;
  return callee.type === 'MemberExpression' &&
    !callee.computed &&
    isUserEventReceiver(callee.object, locals) &&
    propertyName(callee.property) !== 'setup'
    ? callee
    : undefined;
}

function withNamedUserEventImport(rule: Rule.RuleModule): Rule.RuleModule {
  return {
    ...rule,
    create(context) {
      const upstream = rule.create(context);
      const imports = userEventImports(context.sourceCode.ast);
      const hasDefault = imports.some((declaration) =>
        declaration.specifiers.some(({ type }) => type === 'ImportDefaultSpecifier'),
      );
      const locals = {
        named: imports.map(namedUserEvent).find((name) => name !== undefined),
        namespace: imports.map(namespaceUserEvent).find((name) => name !== undefined),
      };
      if (hasDefault || (locals.named === undefined && locals.namespace === undefined)) {
        return upstream;
      }
      return {
        ...upstream,
        CallExpression(node) {
          upstream.CallExpression?.(node);
          const callee = directCall(node, locals);
          if (callee !== undefined) {
            context.report({
              node: callee,
              messageId: 'preferUserEventSetup',
              data: { method: String(propertyName(callee.property)) },
            });
          }
        },
      };
    },
  };
}

/** testing-library's `prefer-user-event-setup`, which also reports direct calls on a named or namespace
 * `userEvent` import. */
export const preferUserEventSetup = withNamedUserEventImport(
  ruleNamed(testingLibrary.rules, 'prefer-user-event-setup'),
);
