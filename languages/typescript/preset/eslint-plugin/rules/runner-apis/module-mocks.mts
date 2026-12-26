import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../../../../../shared/traversal.mts';
import { memberName } from '../analysis/test-code-analysis.mts';
import { requiredLiteral } from '../typed/node-views.mts';

type MockModule = { readonly names: readonly string[]; readonly kind: string };
type Specifier = TSESTree.ImportDeclaration['specifiers'][number];
type Binding = readonly [local: string, kind: string];
export type MockKinds = ReadonlyMap<string, string>;

const DEFAULT_NAME = 'default';
const VITEST = 'vitest';
const PROXYQUIRE = 'proxyquire';
const GLOBAL_KINDS: readonly Binding[] = [
  ['vi', VITEST],
  [VITEST, VITEST],
  ['jest', 'jest'],
];
const MOCK_MODULES = new Map<unknown, MockModule>([
  [VITEST, { names: ['vi', VITEST], kind: VITEST }],
  ['@jest/globals', { names: ['jest'], kind: 'jest' }],
  ['node:test', { names: ['mock'], kind: 'node' }],
  ['mock-require', { names: [DEFAULT_NAME], kind: 'mockRequire' }],
  ['testdouble', { names: [DEFAULT_NAME, '*'], kind: 'testdouble' }],
  ['quibble', { names: [DEFAULT_NAME], kind: 'quibble' }],
  [PROXYQUIRE, { names: [DEFAULT_NAME], kind: PROXYQUIRE }],
  ['esmock', { names: [DEFAULT_NAME], kind: 'esmock' }],
]);
const MOCK_METHODS: Readonly<Record<string, readonly string[]>> = {
  vitest: ['mock', 'doMock'],
  jest: ['mock', 'doMock', 'unstable_mockModule', 'setMock'],
  node: ['module'],
  testdouble: ['replace'],
  quibble: ['esm'],
};
const DIRECT_MOCKS = new Set(['mockRequire', 'quibble']);
const LOADER_METHODS: Readonly<Record<string, readonly string[]>> = {
  proxyquire: ['load'],
  esmock: ['strict', 'strictest', 'partial', 'p'],
};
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
        .map((specifier) => [specifier.local.name, module.kind]);
}

function requiredModule(init: TSESTree.Node): MockModule | undefined {
  const start = chainEnd(init, (current) =>
    current.type === AST_NODE_TYPES.CallExpression &&
    current.callee.type === AST_NODE_TYPES.MemberExpression
      ? current.callee.object
      : undefined,
  );
  const module = MOCK_MODULES.get(requiredLiteral(start));
  return start === init || module?.kind === PROXYQUIRE ? module : undefined;
}

function requireBindings({ id, init }: TSESTree.VariableDeclarator): Binding[] {
  const module = init === null ? undefined : requiredModule(init);
  if (module === undefined) {
    return [];
  }
  const { names, kind } = module;
  if (id.type === AST_NODE_TYPES.ObjectPattern) {
    return id.properties
      .filter((property) => property.type === AST_NODE_TYPES.Property)
      .filter(({ key }) => key.type === AST_NODE_TYPES.Identifier && names.includes(key.name))
      .map(({ value }) => value)
      .filter((value) => value.type === AST_NODE_TYPES.Identifier)
      .map((value) => [value.name, kind]);
  }
  return id.type === AST_NODE_TYPES.Identifier && names.includes(DEFAULT_NAME)
    ? [[id.name, kind]]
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

function calledMock(kinds: MockKinds, callee: TSESTree.Node): 'loader' | 'module' | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    const kind = kinds.get(callee.name) ?? '';
    return kind in LOADER_METHODS ? 'loader' : directMock(kind);
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const { object } = callee;
  const ownerKind = memberName(object) === 'mock' ? 'node' : undefined;
  const kind = object.type === AST_NODE_TYPES.Identifier ? kinds.get(object.name) : ownerKind;
  const method = memberName(callee) ?? '';
  if (LOADER_METHODS[kind ?? '']?.includes(method) === true) {
    return 'loader';
  }
  return MOCK_METHODS[kind ?? '']?.includes(method) === true ? 'module' : undefined;
}

function directMock(kind: string): 'module' | undefined {
  return DIRECT_MOCKS.has(kind) ? 'module' : undefined;
}

export function mockedModules(
  kinds: MockKinds,
  call: TSESTree.CallExpression,
): (string | undefined)[] {
  const mock = calledMock(kinds, call.callee);
  if (mock === 'loader') {
    return loaderMocks(call);
  }
  return mock === 'module' ? [mockedName(call.arguments[0])] : [];
}
