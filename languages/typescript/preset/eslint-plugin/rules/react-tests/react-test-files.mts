import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import path from 'node:path';
import { reachableModules } from '../../../modules/module-resolution.mts';
import { moduleSourcesOf, statementSources } from '../../../modules/module-sources.mts';
import { isBrowserEndToEndTest } from '../analysis/test-code-analysis.mts';
import { moduleMocks } from '../runner-apis/module-mocks.mts';
import { type RunnerApis, runnerApisOf } from '../runner-apis/runner-apis.mts';
import { readLayout } from '../../../head-policy.mts';
import { cachedValue } from '../../../../../../shared/values/caching/cached-value.mts';

type ScopeContext = Pick<
  Readonly<TSESLint.RuleContext<string, readonly unknown[]>>,
  'cwd' | 'filename' | 'settings' | 'sourceCode'
>;
const createObject: <Prototype extends object>(
  prototype: Prototype,
  properties: PropertyDescriptorMap,
) => Prototype = Object.create;
const reactTestModule = /^(?:@testing-library\/.+|react(?:-[^/]+)?(?:\/.*)?|enzyme(?:\/.*)?)$/u;
const projectTestUtilsModule = /^\.{1,2}\/(?:.*\/)?[^/]*test-utils[^/]*$/u;
const testingLibraryModule =
  /^(?:@testing-library\/.+|enzyme(?:\/.*)?|react-test-renderer(?:\/.*)?)$/u;
const testingLibraryQueryModule = /^@testing-library\/(?!user-event$|jest-dom(?:\/|$)).+$/u;
const componentFile = /\.[cm]?[jt]sx$/u;
const TEST_UTILS_NAME = 'test-utils';
const LIMITS = { maxDepth: 4, maxFiles: 50 };
const UTILS_MODULE_SETTING = 'testing-library/utils-module';

function awaited(node: TSESTree.Node | undefined): TSESTree.Node | undefined {
  return node?.type === AST_NODE_TYPES.AwaitExpression ? node.argument : node;
}

function isReactTestModule(source: string): boolean {
  return reactTestModule.test(source) || projectTestUtilsModule.test(source);
}

function moduleNameOf(file: string): string {
  const base = path.basename(file).replace(/\.[^.]+$/u, '');
  return base === 'index' ? path.basename(path.dirname(file)) : base;
}

function isTestHelperModule(file: string): boolean {
  return (
    moduleNameOf(file).includes(TEST_UTILS_NAME) ||
    moduleSourcesOf(file).some((source) => testingLibraryModule.test(source))
  );
}

function reachesTestHelper(source: string, filename: string): boolean {
  function specifiersOf(file: string): readonly string[] {
    return file === filename ? [source] : moduleSourcesOf(file);
  }
  for (const step of reachableModules(filename, specifiersOf, LIMITS)) {
    if (step.file === undefined) {
      return false;
    }
    if (isTestHelperModule(step.file)) {
      return true;
    }
  }
  return false;
}

function topLevelCalls(statement: TSESTree.ProgramStatement): (TSESTree.Node | undefined)[] {
  if (statement.type === AST_NODE_TYPES.ExpressionStatement) {
    return [awaited(statement.expression)];
  }
  return statement.type === AST_NODE_TYPES.VariableDeclaration
    ? statement.declarations.map((declarator) => awaited(declarator.init ?? undefined))
    : [];
}

function mockedSources(
  apis: RunnerApis,
  statement: TSESTree.ProgramStatement,
): (string | undefined)[] {
  return topLevelCalls(statement)
    .filter((node) => node?.type === AST_NODE_TYPES.CallExpression)
    .flatMap((call) => moduleMocks(apis, call).map(({ name }) => name));
}

function topLevelSources(program: TSESTree.Program): (string | undefined)[] {
  const apis = runnerApisOf(program);
  return program.body.flatMap((statement) => [
    ...statementSources(statement),
    ...mockedSources(apis, statement),
  ]);
}

function testHelperOf(sources: readonly string[], filename: string): string | undefined {
  return path.isAbsolute(filename)
    ? sources
        .filter((source) => !isReactTestModule(source))
        .find((source) => reachesTestHelper(source, filename))
    : undefined;
}

type ReactTestScope = {
  readonly inScope: boolean;
  readonly utilsModule: string | undefined;
};

function reactTestScope(context: ScopeContext): ReactTestScope {
  const sources = topLevelSources(context.sourceCode.ast).filter(
    (source) => typeof source === 'string',
  );
  if (sources.some((source) => testingLibraryQueryModule.test(source))) {
    return { inScope: true, utilsModule: undefined };
  }
  const helper = testHelperOf(sources, context.filename);
  const projectFile = path.relative(context.cwd, context.filename).replaceAll('\\', '/');
  const component =
    componentFile.test(context.filename) &&
    !isBrowserEndToEndTest({ sources, projectFile, layout: readLayout() });
  return {
    inScope: component || helper !== undefined || sources.some(isReactTestModule),
    utilsModule: helper,
  };
}

const scopes = new WeakMap<TSESTree.Program, ReactTestScope>();

function scopeOfFile(context: ScopeContext): ReactTestScope {
  return cachedValue(scopes, context.sourceCode.ast, () => reactTestScope(context));
}

function withUtilsModule<Context extends ScopeContext>(context: Context, helper: string): Context {
  const settings = { ...context.settings, [UTILS_MODULE_SETTING]: helper };
  return createObject(context, { settings: { value: settings } });
}

export function inReactTestFilesOnly<MessageIds extends string, Options extends readonly unknown[]>(
  create: TSESLint.RuleCreateFunction<MessageIds, Options>,
): TSESLint.RuleCreateFunction<MessageIds, Options> {
  return (context) => {
    const { inScope, utilsModule } = scopeOfFile(context);
    if (!inScope) {
      return {};
    }
    return create(utilsModule === undefined ? context : withUtilsModule(context, utilsModule));
  };
}
