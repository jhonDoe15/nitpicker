import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../../../../shared/traversal.mts';
import { memberName } from '../analysis/test-code-analysis.mts';
import { requiredLiteral } from '../typed/node-views.mts';

type Method = string | symbol;
type MockApi = { readonly mocks: readonly Method[]; readonly loads: readonly Method[] };
type MockModule = { readonly names: readonly string[]; readonly api: MockApi };
type Specifier = TSESTree.ImportDeclaration['specifiers'][number];
type Binding = readonly [local: string, api: MockApi];
type CalledApi = { readonly api: MockApi | undefined; readonly method: Method };
export type MockKinds = ReadonlyMap<string, MockApi>;

const DEFAULT_NAME = 'default';
const VITEST_NAME = 'vitest';
const DIRECT_CALL = Symbol('direct call');
const VITEST: MockApi = { mocks: ['mock', 'doMock'], loads: [] };
const JEST: MockApi = { mocks: [...VITEST.mocks, 'unstable_mockModule', 'setMock'], loads: [] };
const NODE: MockApi = { mocks: ['module'], loads: [] };
const MOCK_REQUIRE: MockApi = { mocks: [DIRECT_CALL], loads: [] };
const TESTDOUBLE: MockApi = { mocks: ['replace'], loads: [] };
const QUIBBLE: MockApi = { mocks: [DIRECT_CALL, 'esm'], loads: [] };
const PROXYQUIRE: MockApi = { mocks: [], loads: [DIRECT_CALL, 'load'] };
const ESMOCK: MockApi = { mocks: [], loads: [DIRECT_CALL, 'strict', 'strictest', 'partial', 'p'] };
const GLOBAL_KINDS: readonly Binding[] = [
  ['vi', VITEST],
  [VITEST_NAME, VITEST],
  ['jest', JEST],
];
const MOCK_MODULES = new Map<unknown, MockModule>([
  [VITEST_NAME, { names: ['vi', VITEST_NAME], api: VITEST }],
  ['@jest/globals', { names: ['jest'], api: JEST }],
  ['node:test', { names: ['mock'], api: NODE }],
  ['mock-require', { names: [DEFAULT_NAME], api: MOCK_REQUIRE }],
  ['testdouble', { names: [DEFAULT_NAME, '*'], api: TESTDOUBLE }],
  ['quibble', { names: [DEFAULT_NAME], api: QUIBBLE }],
  ['proxyquire', { names: [DEFAULT_NAME], api: PROXYQUIRE }],
  ['esmock', { names: [DEFAULT_NAME], api: ESMOCK }],
]);
const LOADER_ARGUMENTS = { start: 1, end: 3 };

function importedName(specifier: Specifier): string {
  if (specifier.type === AST_NODE_TYPES.ImportSpecifier) {
    const { imported } = specifier;
    return imported.type === AST_NODE_TYPES.Identifier ? imported.name : imported.value;
  }
  return specifier.type === AST_NODE_TYPES.ImportDefaultSpecifier ? DEFAULT_NAME : '*';
}

function importBindings(node: TSESTree.ImportDeclaration): Binding[] {
  const module = node.importKind === 'type' ? undefined : MOCK_MODULES.get(node.source.value);
  return module === undefined
    ? []
    : node.specifiers
        .filter((specifier) => module.names.includes(importedName(specifier)))
        .map((specifier) => [specifier.local.name, module.api]);
}

function requiredModule(init: TSESTree.Node): MockModule | undefined {
  const start = chainEnd(init, (current) =>
    current.type === AST_NODE_TYPES.CallExpression &&
    current.callee.type === AST_NODE_TYPES.MemberExpression
      ? current.callee.object
      : undefined,
  );
  const module = MOCK_MODULES.get(requiredLiteral(start));
  return start === init || module?.api === PROXYQUIRE ? module : undefined;
}

function requireBindings({ id, init }: TSESTree.VariableDeclarator): Binding[] {
  const module = init === null ? undefined : requiredModule(init);
  if (module === undefined) {
    return [];
  }
  const { names, api } = module;
  if (id.type === AST_NODE_TYPES.ObjectPattern) {
    return id.properties
      .filter((property) => property.type === AST_NODE_TYPES.Property)
      .filter(({ key }) => key.type === AST_NODE_TYPES.Identifier && names.includes(key.name))
      .map(({ value }) => value)
      .filter((value) => value.type === AST_NODE_TYPES.Identifier)
      .map((value) => [value.name, api]);
  }
  return id.type === AST_NODE_TYPES.Identifier && names.includes(DEFAULT_NAME)
    ? [[id.name, api]]
    : [];
}

export function mockKindsOf(program: TSESTree.Program): MockKinds {
  const imports = program.body.filter((each) => each.type === AST_NODE_TYPES.ImportDeclaration);
  const declarators = program.body
    .filter((each) => each.type === AST_NODE_TYPES.VariableDeclaration)
    .flatMap((each): TSESTree.VariableDeclarator[] => each.declarations);
  return new Map([
    ...GLOBAL_KINDS,
    ...imports.flatMap(importBindings),
    ...declarators.flatMap(requireBindings),
  ]);
}

function mockedName(node: TSESTree.Node | undefined): string | undefined {
  const source = node?.type === AST_NODE_TYPES.ImportExpression ? node.source : node;
  return source?.type === AST_NODE_TYPES.Literal && typeof source.value === 'string'
    ? source.value
    : undefined;
}

function loaderMocks(call: TSESTree.CallExpression): (string | undefined)[] {
  return call.arguments
    .slice(LOADER_ARGUMENTS.start, LOADER_ARGUMENTS.end)
    .filter((argument) => argument.type === AST_NODE_TYPES.ObjectExpression)
    .flatMap((argument) => argument.properties)
    .filter((property) => property.type === AST_NODE_TYPES.Property)
    .map(({ key, computed }) =>
      key.type === AST_NODE_TYPES.Identifier && !computed ? key.name : mockedName(key),
    );
}

function ownerApi(kinds: MockKinds, owner: TSESTree.Node): MockApi | undefined {
  if (owner.type === AST_NODE_TYPES.Identifier) {
    return kinds.get(owner.name);
  }
  return memberName(owner) === 'mock' ? NODE : undefined;
}

function calledApi(kinds: MockKinds, callee: TSESTree.Node): CalledApi {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return { api: kinds.get(callee.name), method: DIRECT_CALL };
  }
  return callee.type === AST_NODE_TYPES.MemberExpression
    ? { api: ownerApi(kinds, callee.object), method: memberName(callee) ?? '' }
    : { api: undefined, method: '' };
}

export function mockedModules(
  kinds: MockKinds,
  call: TSESTree.CallExpression,
): (string | undefined)[] {
  const { api, method } = calledApi(kinds, call.callee);
  if (api?.loads.includes(method) === true) {
    return loaderMocks(call);
  }
  return api?.mocks.includes(method) === true ? [mockedName(call.arguments[0])] : [];
}
