import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type TypedServer,
  startTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import { useTemporaryProjects } from '../../../preset/test-support/temporary-projects.mts';
import { nativeCompilerPath } from '../../typed-engine/compiler-binary.mts';
import type { NativeDiagnostic } from '../native-api.mts';
import { servedCollected } from './served-diagnostics.mts';

const { projectWith } = useTemporaryProjects('nitpicker-ambient-parity-', {
  resolveSymlinks: true,
});

const engine = findEngine(process.env);
const compiler = nativeCompilerPath({ compiler: 'tsgo', environment: process.env });
const runnable = engine !== undefined && compiler !== undefined;

const OPTIONS = {
  strict: true,
  skipLibCheck: true,
  noEmit: true,
  target: 'ES2022',
  lib: ['ES2022'],
  types: [],
  module: 'ESNext',
  moduleResolution: 'Bundler',
};

function installed(name: string, text: string): Record<string, string> {
  return {
    [`node_modules/${name}/package.json`]: JSON.stringify({ name, types: 'index.d.ts' }),
    [`node_modules/${name}/index.d.ts`]: text,
  };
}

function augmenting(name: string, member: string, imports = ''): string {
  return `${imports}declare module '${name}' {\n  interface Options {\n    ${member}: string;\n  }\n}\nexport {};\n`;
}

const HEAVY = "import 'heavy';\n";

const REPOSITORY = {
  '.git/HEAD': 'ref: refs/heads/main\n',
  'tsconfig.json': JSON.stringify({ compilerOptions: OPTIONS, include: ['types', 'app'] }),
  ...installed('used', 'export interface Options { own: string }\n'),
  ...installed('heavy', "import './deep';\nexport interface Options { own: string }\n"),
  ...installed('@w/app', 'export {};\n'),
  ...installed('brings-global', 'declare global {\n  var FROM_IMPORT: number;\n}\nexport {};\n'),
  'node_modules/heavy/deep.d.ts': 'export interface Deep {}\n',
};

type Case = {
  readonly types: Readonly<Record<string, string>>;
  readonly app: string;
  /** Files of the repository that the narrowed program leaves out. */
  readonly without: readonly string[];
  readonly codes: readonly number[];
  readonly options?: Readonly<Record<string, unknown>>;
  /** More packages of the repository, with the text of their types. */
  readonly packages?: Readonly<Record<string, string>>;
};

const USES = "import type { Options } from 'used';\nexport const read = (o: Options) => ";

const LEFT_OUT = [
  'types/heavy.d.ts',
  'node_modules/heavy/index.d.ts',
  'node_modules/heavy/deep.d.ts',
] as const;

const PASSED_ON = {
  types: {
    'heavy.d.ts': augmenting('heavy', 'added', HEAVY),
    'outer.d.ts': augmenting('outer', 'added', "import 'outer';\n"),
  },
  app: `${USES}[o.own, o.added, o.typo];\n`,
  without: LEFT_OUT,
  codes: [2339],
};

const CASES: Readonly<Record<string, Case>> = {
  'leaves out a file that augments a module the package does not load': {
    types: {
      'heavy.d.ts': augmenting('heavy', 'added', HEAVY),
      'used.d.ts': augmenting('used', 'added'),
    },
    app: `${USES}[o.own, o.added, o.typo];\n`,
    without: LEFT_OUT,
    codes: [2339],
  },
  'keeps a file that augments a package which passes the used one on by name': {
    ...PASSED_ON,
    packages: { outer: "export { Options } from 'used';\n" },
  },
  'keeps a file that augments a package which imports the used one and exports it': {
    ...PASSED_ON,
    packages: { outer: "import { Options } from 'used';\nexport { Options };\n" },
  },
  'keeps the order of modules that a left out file loads first': {
    types: { 'heavy.d.ts': augmenting('heavy', 'added', "import 'second';\nimport 'first';\n") },
    app: [
      "import { parse } from 'first';\nimport { load } from 'second';\n",
      'export const read = (raw: boolean) => (raw ? parse() : load()).value;\n',
    ].join(''),
    packages: {
      first: 'export declare function parse(): { ok: true; value: string } | { ok: false };\n',
      second: 'export declare function load(): { data: string };\n',
    },
    without: ['types/heavy.d.ts'],
    codes: [2339],
  },
  'keeps the order of ambient files that load each other': {
    types: {
      'a.d.ts': "import './b';\ndeclare global {\n  var LEVEL: number;\n}\n",
      'b.d.ts': "import './a';\ndeclare global {\n  var LEVEL: string;\n}\n",
      'heavy.d.ts': augmenting('heavy', 'added', HEAVY),
    },
    app: 'export const read: boolean = LEVEL;\n',
    without: LEFT_OUT,
    codes: [2322],
  },
  'opens the whole program when a declaration cannot name a type': {
    types: { 'heavy.d.ts': augmenting('heavy', 'added', `${HEAVY}import 'nice';\n`) },
    app: "import { make } from 'maker';\nexport const made = make();\nexport const no: string = 1;\n",
    packages: {
      maker: "import { Deep } from 'inner';\nexport declare function make(): Deep;\n",
      'maker/node_modules/inner': 'export interface Deep {\n  deep: 1;\n}\n',
      nice: "export { Deep } from '../maker/node_modules/inner';\n",
    },
    without: [],
    codes: [2322],
    options: { declaration: true },
  },
  'keeps a global that only an import of a left out file declares': {
    types: { 'heavy.d.ts': augmenting('heavy', 'added', `${HEAVY}import 'brings-global';\n`) },
    app: 'export const read = [FROM_IMPORT, NOT_THERE];\n',
    without: LEFT_OUT,
    codes: [2304],
  },
  'keeps a file that augments what another one brings in': {
    types: {
      'first.d.ts':
        "import type { Options as Heavy } from 'heavy';\ndeclare module 'used' {\n  interface Options {\n    heavy: Heavy;\n  }\n}\n",
      'second.d.ts': augmenting('heavy', 'added'),
    },
    app: `${USES}[o.heavy.own, o.heavy.added, o.heavy.typo];\n`,
    without: [],
    codes: [2339],
  },
  'keeps a file that asks for a library the package lacks': {
    types: {
      'heavy.d.ts': `/* first */ /// <reference LIB="dom" />\n${augmenting('heavy', 'added', HEAVY)}`,
    },
    app: 'export const read = [document.title, nowhere.title];\n',
    without: [],
    codes: [2304],
  },
  'opens the whole program when an ambient file imports sources the package leaves out': {
    types: {
      'heavy.d.ts': `${HEAVY}import '../app/extra/wrong';\ndeclare module 'heavy' {}\n`,
    },
    app: 'export const read = 1;\n',
    without: [],
    codes: [2322],
  },
  'opens the whole program when its paths put a left out source in the place of an import': {
    types: { 'heavy.d.ts': `${HEAVY}import '@w/app';\n${augmenting('heavy', 'added')}` },
    app: 'export const read = 1;\n',
    without: [],
    codes: [2322],
    options: { paths: { '@w/app': ['./extra/wrong.ts'] } },
  },
  'opens the whole program when the config has an error': {
    types: { 'heavy.d.ts': augmenting('heavy', 'added', HEAVY) },
    app: "export const read: number = 'text';\n",
    without: [],
    codes: [2322],
    options: { fooBar: true },
  },
};

let server: TypedServer | undefined;

beforeAll(async () => {
  if (runnable) {
    server = await startTypedServer(process.env, { binary: engine });
  }
});

afterAll(async () => {
  await server?.close();
});

function lines(root: string, diagnostics: readonly NativeDiagnostic[] | undefined): string[] {
  return (diagnostics ?? [])
    .map(({ fileName, pos, end, code, text }) =>
      [path.relative(root, fileName ?? ''), pos, end, code, text].join(' '),
    )
    .toSorted();
}

function repository({ types, app, options, packages }: Case): string {
  return projectWith({
    ...REPOSITORY,
    ...Object.fromEntries(
      Object.entries(packages ?? {}).flatMap(([name, text]) =>
        Object.entries(installed(name, text)),
      ),
    ),
    ...Object.fromEntries(Object.entries(types).map(([name, text]) => [`types/${name}`, text])),
    'app/src/index.ts': app,
    'app/extra/wrong.ts': "export const wrong: number = 'text';\n",
    'app/config.json': configOf(Object.keys(types), options),
    'app/scoped.json': configOf([]),
  });
}

function configOf(types: readonly string[], compilerOptions = {}): string {
  return JSON.stringify({
    extends: '../tsconfig.json',
    compilerOptions,
    include: ['src'],
    files: types.map((name) => `../types/${name}`),
  });
}

describe.runIf(runnable)('a type check without the ambient files that change nothing', () => {
  it.each(Object.entries(CASES))('%s', async (_name, given) => {
    const root = repository(given);
    const reportedRoot = path.join(root, 'app');
    const request = {
      configPath: path.join(reportedRoot, 'config.json'),
      scopedConfigPath: path.join(reportedRoot, 'scoped.json'),
      compiler: 'tsgo',
      environment: server?.environment ?? {},
    } as const;

    const whole = await servedCollected(request);
    const narrowed = await servedCollected({ ...request, reportedRoot });

    const inApp = whole?.diagnostics.filter(({ fileName }) => fileName?.startsWith(reportedRoot));
    expect(narrowed?.diagnostics.map(({ code }) => code)).toEqual(given.codes);
    expect(lines(root, narrowed?.diagnostics)).toEqual(lines(root, inApp));
    const left = whole?.files?.complete.filter(
      (file) => narrowed?.files?.complete.includes(file) !== true,
    );
    expect(left?.map((file) => path.relative(root, file)).toSorted()).toEqual(
      [...given.without].toSorted(),
    );
  });
});
