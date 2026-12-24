import path from 'node:path';
import ts from 'typescript';
import { expect, it } from 'vitest';
import { findUnusedPublicContractMethods, hasImplementingClass } from './public-contract-usage.mts';

const IMPLEMENTED_PORT =
  'export interface Port { required(): void; optional(): void; } ' +
  'export class Implementation implements Port { required() {} optional() {} }';

const INDEXED = 'declare global { interface Array<T> { length: number; [at: number]: T; } }';

type LookupSpy = (name: string | symbol) => void;

type FixtureOptions = {
  readonly contract?: string;
  readonly spy?: LookupSpy;
  readonly extra?: Readonly<Record<string, string>>;
};

function spiedChecker(program: ts.Program, spy: LookupSpy): void {
  const getTypeChecker = program.getTypeChecker.bind(program);
  program.getTypeChecker = () =>
    new Proxy(getTypeChecker(), {
      get(target, name) {
        if (name === 'getSymbolAtLocation') {
          return () => {
            spy(name);
          };
        }
        if (name === 'getTypeAtLocation') {
          return (node: ts.Node) => {
            spy(name);
            return target.getTypeAtLocation(node);
          };
        }
        const value: unknown = Reflect.get(target, name);
        return value;
      },
    });
}

function analyzeFixture(consumer: string, testConsumer = '', options: FixtureOptions = {}) {
  const contract = options.contract ?? IMPLEMENTED_PORT;
  const sources = new Map([
    ['/contract.ts', contract],
    ['/consumer.ts', `import { Implementation, Port } from "./contract"; ${consumer}`],
    ['/consumer.test.ts', `import { Implementation } from "./contract"; ${testConsumer}`],
    ...Object.entries(options.extra ?? {}),
  ]);
  const host = ts.createCompilerHost({ noLib: true });
  host.getSourceFile = (fileName, languageVersion) => {
    const source = sources.get(fileName);
    return source === undefined
      ? undefined
      : ts.createSourceFile(fileName, source, languageVersion, true);
  };
  host.fileExists = (fileName) => sources.has(fileName);
  host.readFile = (fileName) => sources.get(fileName);
  host.resolveModuleNameLiterals = (literals, containingFile) =>
    literals.map((literal) => ({
      resolvedModule: {
        resolvedFileName: path.resolve(path.dirname(containingFile), `${literal.text}.ts`),
        extension: ts.Extension.Ts,
      },
    }));
  const program = ts.createProgram(
    [...sources.keys()],
    { noLib: true, module: ts.ModuleKind.CommonJS },
    host,
  );
  if (options.spy !== undefined) {
    spiedChecker(program, options.spy);
  }
  return findUnusedPublicContractMethods(program, { sourceRoot: '/' });
}

it('reports unused public methods without counting unrelated names or test-only consumers', () => {
  expect(
    analyzeFixture(
      'new Implementation().required(); const unrelated = { optional() {} }; unrelated.optional();',
      'new Implementation().optional();',
    ),
  ).toEqual([{ file: 'contract.ts', contract: 'Port', method: 'optional' }]);
});

it('accepts interface-typed consumers and concrete consumers', () => {
  expect(
    analyzeFixture(
      'const port: Port = new Implementation(); port.required(); new Implementation().optional();',
    ),
  ).toEqual([]);
});

it('recognizes method references passed through destructuring', () => {
  expect(
    analyzeFixture('const { required, optional: run } = new Implementation(); required(); run();'),
  ).toEqual([]);
});

it.each([
  'function run({ required, optional }: Port) { required(); optional(); } run(new Implementation());',
  'const run = ({ inner: { required, optional } }: { inner: Port }) => { required(); optional(); }; run;',
  'const make: (use: (port: Port) => void) => void = () => {}; make(({ required, optional }) => {});',
  'const { "required": x, ["optional"]: y }: Port = new Implementation(); x(); y();',
  'let required, y; const port: Port = new Implementation(); ({ required, optional: y } = port);',
  'let x, y; const port: { inner: Port } = { inner: new Implementation() }; ({ inner: { required: x, optional: y } } = port);',
  `${INDEXED} let x, y; const ports: Port[] = []; for ({ required: x, optional: y } of ports) {}`,
  `${INDEXED} let x, y; const all: { inner: Port }[] = []; [{ inner: { required: x, optional: y } }] = all;`,
])('counts a member read by a destructuring pattern: %s', (consumer) => {
  expect(analyzeFixture(consumer)).toEqual([]);
});

it.each([
  'const required = 1; const optional = 2; const held = { required, optional }; held;',
  "const key = 'required'; const read = (port: Port) => { const { [key]: x, ...others } = port; return x; }; read;",
  'let held; const run = () => {}; held = { required: run, optional: [{ optional: run }] };',
])('does not count an object literal that is no pattern: %s', (consumer) => {
  expect(analyzeFixture(consumer).map(({ method }) => method)).toEqual(['optional', 'required']);
});

it('recognizes literal element access through the public interface', () => {
  expect(
    analyzeFixture(
      "const port: Port = new Implementation(); port['required'](); port['optional']();",
    ),
  ).toEqual([]);
});

it('does not treat self-calls as external consumers of a public contract', () => {
  expect(
    analyzeFixture(
      'class Adapter implements Port { required() { this.optional(); } optional() {} } new Adapter().required();',
    ),
  ).toEqual([{ file: 'contract.ts', contract: 'Port', method: 'optional' }]);
});

it('looks up no symbols when no class implements an exported interface', () => {
  const lookups: (string | symbol)[] = [];
  const consumer = 'const value = { run() {} }; value.run(); const { run } = value; run();';
  const contract =
    'export interface Port { required(): void; } export class Plain { required() {} }';
  expect(
    analyzeFixture(consumer, '', {
      contract,
      spy: (name) => {
        lookups.push(name);
      },
    }),
  ).toEqual([]);
  expect(lookups).toEqual([]);
});

it('asks the checker only about accesses that can name a contract method', () => {
  const lookups: (string | symbol)[] = [];
  const consumer =
    'const other = { unrelated() {} }; const key = "unrelated" as const; ' +
    "other.unrelated(); other['unrelated'](); other[key](); new Implementation().required();";
  expect(
    analyzeFixture(consumer, '', {
      spy: (name) => {
        lookups.push(name);
      },
    }),
  ).toEqual([
    { file: 'contract.ts', contract: 'Port', method: 'optional' },
    { file: 'contract.ts', contract: 'Port', method: 'required' },
  ]);
  expect(lookups).toEqual([
    'getTypeAtLocation',
    'getTypeAtLocation',
    'getSymbolAtLocation',
    'getSymbolAtLocation',
  ]);
});

function typeLookups(consumer: string): (string | symbol)[] {
  const lookups: (string | symbol)[] = [];
  analyzeFixture(consumer, '', {
    spy: (name) => {
      lookups.push(name);
    },
  });
  return lookups;
}

it('asks for the type of a destructured value only when a binding can name a contract method', () => {
  const contractOnly = typeLookups('');
  expect(typeLookups('const { unrelated } = { unrelated() {} }; unrelated();')).toEqual(
    contractOnly,
  );
  expect(typeLookups('const { required } = new Implementation(); required();')).toEqual([
    ...contractOnly,
    'getTypeAtLocation',
  ]);
});

it('counts a use through a renamed binding and still not one through a variable key', () => {
  expect(
    analyzeFixture(
      'const port: Port = new Implementation(); const key = "required" as const; port[key](); ' +
        'const { optional: unrelated } = port; unrelated();',
    ),
  ).toEqual([{ file: 'contract.ts', contract: 'Port', method: 'required' }]);
});

it('leaves out methods a contract inherits from a library interface', () => {
  const contract =
    'import { Listing } from "./lib.listing.d"; ' +
    'export interface Port extends Listing { required(): void; } ' +
    'export class Implementation implements Port { required() {} values() { return []; } }';
  expect(
    analyzeFixture('', '', {
      contract,
      extra: { '/lib.listing.d.ts': 'export interface Listing { values(): unknown[]; }' },
    }),
  ).toEqual([{ file: 'contract.ts', contract: 'Port', method: 'required' }]);
});

it('does not count an array binding as a use of a contract method', () => {
  expect(
    analyzeFixture(
      'const port: Port = new Implementation(); port.optional(); const [required] = [1];',
    ),
  ).toEqual([{ file: 'contract.ts', contract: 'Port', method: 'required' }]);
});

it('reports a contract method that the implementing class does not declare', () => {
  const contract =
    'export interface Port { required(): void; optional(): void; } ' +
    'export class Implementation implements Port { required() {} }';

  expect(analyzeFixture('new Implementation().required();', '', { contract })).toEqual([
    { file: 'contract.ts', contract: 'Port', method: 'optional' },
  ]);
});

it('fails instead of passing over a listed source file that cannot be read', () => {
  expect(() => hasImplementingClass(['/nowhere/missing.ts'], '/nowhere')).toThrow(/ENOENT/u);
});
