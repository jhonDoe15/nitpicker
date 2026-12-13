import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import path from 'node:path';
import { moduleMocks } from '../../runner-apis/module-mocks.mts';
import { createRunnerApis, runnerApiVisitors } from '../../runner-apis/runner-apis.mts';
import { readLayout } from '../../typed/policy-views.mts';

const EXPLICIT_INFRASTRUCTURE_SEAM = /(?:^|[/.-])(?:fixtures?|infrastructure|seams?)(?:[/.-]|$)/;
const SCRIPT_EXTENSION = /\.[cm]?[jt]sx?$/u;
const TEST_SUFFIX = /\.(?:test|spec|e2e-spec|e2e|unit|integration)$/u;
const NAME_SEPARATORS = /[-_.]/gu;

function comparable(name: string): string {
  return name.replace(NAME_SEPARATORS, '').toLowerCase();
}

export function testSubjectName(filename: string): string {
  return comparable(
    path.posix.basename(filename).replace(SCRIPT_EXTENSION, '').replace(TEST_SUFFIX, ''),
  );
}

export function moduleName(source: string): string {
  const base = path.posix.basename(source).replace(SCRIPT_EXTENSION, '');
  return comparable(base === 'index' ? path.posix.basename(path.posix.dirname(source)) : base);
}

function isRuntimeImport(node: TSESTree.ImportDeclaration): boolean {
  return (
    node.importKind !== 'type' &&
    (node.specifiers.length === 0 ||
      node.specifiers.some(
        (specifier) =>
          specifier.type !== AST_NODE_TYPES.ImportSpecifier || specifier.importKind !== 'type',
      ))
  );
}

export function isProductionModule(filename: string, source: string): boolean {
  if (!source.startsWith('.')) {
    return readLayout().sourceRootOf(source) !== undefined;
  }
  const resolved = path.resolve(path.dirname(filename), source).replaceAll('\\', '/');
  const projectRelative = readLayout().sourcePathOf(resolved);
  return projectRelative !== undefined && !readLayout().isTestFile(projectRelative);
}

export const rule: TSESLint.RuleModule<'mockedSubject'> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Prevent a test from mocking the production module it imports as its subject',
    },
    schema: [],
    messages: {
      mockedSubject: 'Do not mock the production subject {{source}}.',
    },
  },
  create(context) {
    const filename = context.filename.replaceAll('\\', '/');
    const subject = testSubjectName(filename);
    const productionImports = new Set<string>();
    const mocks: { readonly node: TSESTree.CallExpression; readonly source: string }[] = [];
    const apis = createRunnerApis();
    const apiVisitors = runnerApiVisitors(apis);

    return {
      ...apiVisitors,
      ImportDeclaration(node) {
        apiVisitors.ImportDeclaration(node);
        const source = node.source.value;
        if (
          typeof source === 'string' &&
          isRuntimeImport(node) &&
          isProductionModule(filename, source) &&
          !EXPLICIT_INFRASTRUCTURE_SEAM.test(source)
        ) {
          productionImports.add(source);
        }
      },
      CallExpression(node) {
        for (const { name } of moduleMocks(apis, node)) {
          if (name !== undefined) {
            mocks.push({ node, source: name });
          }
        }
      },
      'Program:exit'() {
        for (const mock of mocks) {
          if (
            productionImports.has(mock.source) &&
            (moduleName(mock.source) === subject || productionImports.size === 1)
          ) {
            context.report({
              node: mock.node,
              messageId: 'mockedSubject',
              data: { source: mock.source },
            });
          }
        }
      },
    };
  },
};
