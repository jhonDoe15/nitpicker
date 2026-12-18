import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import path from 'node:path';
import { moduleMocks } from '../../runner-apis/module-mocks.mts';
import {
  createRunnerApis,
  propertyName,
  runnerApiVisitors,
} from '../../runner-apis/runner-apis.mts';
import { readLayout } from '../../typed/policy-views.mts';

const EXPLICIT_INFRASTRUCTURE_SEAM = /(?:^|[/.-])(?:fixtures?|infrastructure|seams?)(?:[/.-]|$)/;
const SCRIPT_EXTENSION = /\.[cm]?[jt]sx?$/u;
const TEST_SUFFIX = /\.(?:test|spec|e2e-spec|e2e|unit|integration)$/u;
const NAME_SEPARATORS = /[-_.]/gu;
const MODULE_LOADERS = new Set(['require', 'importActual', 'requireActual']);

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

function loaderName(callee: TSESTree.Expression): string | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression ? propertyName(callee) : undefined;
}

function loadedModule(
  node: TSESTree.CallExpression,
): { readonly source: string | undefined } | undefined {
  const name = loaderName(node.callee);
  if (name === undefined || !MODULE_LOADERS.has(name)) {
    return undefined;
  }
  return { source: literalSource(node.arguments[0]) };
}

function literalSource(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.Literal && typeof node.value === 'string'
    ? node.value
    : undefined;
}

type MockedCall = { readonly node: TSESTree.CallExpression; readonly source: string };
type SubjectState = {
  readonly subject: string;
  readonly productionImports: ReadonlySet<string>;
  readonly loaded: readonly (string | undefined)[];
};

function reportMockedSubjects(
  context: Readonly<TSESLint.RuleContext<'mockedSubject', []>>,
  mocks: readonly MockedCall[],
  state: SubjectState,
): void {
  for (const mock of mocks) {
    const namedSubject = moduleName(mock.source) === state.subject;
    const loadsSubjectAnotherWay = state.loaded.some((module) => module !== mock.source);
    if (
      state.productionImports.has(mock.source) &&
      (namedSubject || (state.productionImports.size === 1 && !loadsSubjectAnotherWay))
    ) {
      context.report({
        node: mock.node,
        messageId: 'mockedSubject',
        data: { source: mock.source },
      });
    }
  }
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
    const loaded: (string | undefined)[] = [];
    const mocks: MockedCall[] = [];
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
      ImportExpression(node) {
        loaded.push(literalSource(node.source));
      },
      CallExpression(node) {
        const module = loadedModule(node);
        if (module !== undefined) {
          loaded.push(module.source);
        }
        for (const { name } of moduleMocks(apis, node)) {
          if (name !== undefined) {
            mocks.push({ node, source: name });
          }
        }
      },
      'Program:exit'() {
        reportMockedSubjects(context, mocks, { subject, productionImports, loaded });
      },
    };
  },
};
