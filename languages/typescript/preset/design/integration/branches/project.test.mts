import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { takeProjectProgram } from '../../../unused-api/program.mts';
import { createProject, removeProject } from '../../test-support/project.mts';
import { engineDesignPart } from '../../engine/engine-facts.mts';
import { designFacts } from '../../facts.mts';
import { withCallFacts } from '../../model/call-facts.mts';
import { moduleFacts } from '../../project.mts';
import { publicSurface } from '../../publication.mts';
import { createContext } from '../../../unused-api/context.mts';
import { loadPackages } from '../../../unused-api/workspace/packages.mts';
import { readLayout } from '../../../head-policy.mts';

const hasEngine = findEngine(process.env) !== undefined;

const FILES = {
  'tsconfig.json': { compilerOptions: { strict: true }, include: ['src'] },
  'listed.json': { compilerOptions: {}, files: ['src/index.ts', 'src/missing.ts'] },
  'src/index.ts': [
    "export { gone } from './nowhere';",
    "export { helper } from './helper';",
    "import { thing } from 'library';",
    'export function shown(): number { return thing; }',
    'const hidden = 1;',
  ].join('\n'),
  'src/helper.ts': 'export function helper(): void {}\n',
  'src/script.ts': 'function loose(): void {}\n',
};

let root: string;

beforeAll(() => {
  root = createProject({ manifest: { name: 'lib', exports: './src/index.ts' }, files: FILES });
});

afterAll(() => {
  removeProject(root);
});

function layoutWithoutEntryPoints() {
  const layout = { ...readLayout(process.env) };
  Reflect.deleteProperty(layout, 'entryPoints');
  return layout;
}

function request(config = 'tsconfig.json') {
  const layout = readLayout(process.env);
  return {
    projectRoot: root,
    configPath: path.join(root, config),
    packagesInfo: loadPackages(root, layout),
    layout,
    environment: process.env,
    frameworks: undefined,
  };
}

function sourceNamed(name: string) {
  const program = takeProjectProgram(request());
  const source = program.getSourceFile(path.join(root, name));
  if (source === undefined) {
    throw new Error(`${name} is not in the program`);
  }
  return { checker: program.getTypeChecker(), source };
}

function enginePart(config?: string) {
  const engine = engineDesignPart(request(config));
  if (engine === undefined) {
    throw new Error('the engine part was not planned');
  }
  return engine;
}

describe('design facts for a project the policy says little about', () => {
  it('reads exports and imports when the config sets no path mapping', () => {
    const given = request();
    const unnamed = { packages: [], packageOf: () => undefined };
    const program = takeProjectProgram({ ...given, packagesInfo: unnamed });
    const context = createContext({ ...given, program });
    const facts = designFacts({ ...given, context });

    expect(facts.callables.map(({ id, published }) => [id, published])).toEqual([
      ['src/helper.ts#helper', true],
      ['src/index.ts#shown', true],
      ['src/script.ts#loose', undefined],
    ]);
  });

  it('marks no module as an entry when the layout lists no entry points', () => {
    const layout = layoutWithoutEntryPoints();

    expect(moduleFacts([{ path: 'src/index.ts' }], layout)).toEqual([
      { file: 'src/index.ts', role: 'production' },
    ]);
  });
});

describe('the published declarations of a package', () => {
  it.each([
    ['src/script.ts', 0, false],
    ['src/index.ts', 3, true],
    ['src/index.ts', 4, false],
  ])('tells whether, in %s, statement %i is published', (name, statement, published) => {
    const { checker, source } = sourceNamed(name);
    const surface = publicSurface({ ...request(), checker });
    const node = source.statements[statement];

    expect(node && surface.isPublished(node)).toBe(published);
  });
});

describe('the design part planned for the engine', () => {
  it('plans nothing when the config lives outside the project root', () => {
    expect(engineDesignPart(request(path.join('src', 'tsconfig.json')))).toBeUndefined();
  });

  it('hands over every listed source, an unreadable one too, with no path mapping', () => {
    const { input } = enginePart('listed.json').part;

    expect(input).toEqual({
      files: [
        [path.join(root, 'src/index.ts'), { path: 'src/index.ts', frameworkDefault: false }],
        [path.join(root, 'src/missing.ts'), { path: 'src/missing.ts', frameworkDefault: false }],
      ],
      anySpecifier: false,
      pathPrefixes: ['lib', 'lib/'],
      published: true,
      implicitAny: true,
    });
  });

  it('marks the answered facts the package publishes and defaults unknown kinds', () => {
    const file = path.join(root, 'src/index.ts');
    const other = path.join(root, 'src/script.ts');
    const identity = { file: 'src/index.ts', line: 1, exported: true };
    const answer = {
      types: [{ ...identity, id: 'index', name: 'index', kind: 'module', moduleFile: file }],
      callables: [
        {
          ...identity,
          id: 'a',
          name: 'a',
          kind: 'unheard',
          exportedAs: { file, names: ['shown'] },
        },
        { ...identity, id: 'b', name: 'b', kind: 'method', exportedAs: { file: other, names: [] } },
      ],
    };

    const { types, callables } = enginePart().read(answer) ?? { types: [], callables: [] };

    expect([...types, ...callables]).toEqual([
      { ...identity, id: 'index', name: 'index', kind: 'module', published: true },
      { ...identity, id: 'a', name: 'a', kind: 'function', published: true },
      { ...identity, id: 'b', name: 'b', kind: 'method' },
    ]);
  });

  it('publishes nothing for a private package', () => {
    const file = path.join(root, 'src/index.ts');
    const unnamed = { packages: [], packageOf: () => undefined };
    const engine = engineDesignPart({ ...request(), packagesInfo: unnamed });
    const answer = { types: [{ id: 'index', moduleFile: file }], callables: [] };

    expect(engine?.read(answer)?.types.map(({ published }) => published)).toEqual([undefined]);
  });
});

describe('call facts of a workspace', () => {
  const USED = [
    'export function log(text: string, loud: boolean): number {',
    '  console.log(loud ? text.toUpperCase() : text);',
    '  return 1;',
    '}',
    "log('a', true);",
    "log('b', true);",
  ].join('\n');
  let workspace: string;

  beforeAll(() => {
    workspace = createProject({
      manifest: { name: 'root', private: true, workspaces: ['packages/*'] },
      files: {
        'packages/lib/package.json': { name: 'lib', main: 'src/used.ts' },
        'packages/lib/src/used.ts': USED,
        'packages/app/package.json': { name: 'app', private: true },
        'packages/app/src/used.ts': USED,
      },
    });
  });

  afterAll(() => {
    removeProject(workspace);
  });

  it.runIf(hasEngine)('drops the rows that a published package exports', () => {
    const layout = layoutWithoutEntryPoints();
    const files = ['packages/app/src/used.ts', 'packages/lib/src/used.ts'];
    const facts = { modules: files.map((file) => ({ file, role: 'production' })) };

    const { unused, needless } = withCallFacts(
      { ...facts, types: [], callables: [] },
      {
        projectRoot: workspace,
        packagesInfo: loadPackages(workspace, layout),
        layout,
        frameworks: undefined,
        environment: process.env,
        importers: [],
      },
    );

    expect([unused, needless].flat().map((row) => fieldOf(row, 'file'))).toEqual([
      'packages/app/src/used.ts',
      'packages/app/src/used.ts',
    ]);
  });

  it.runIf(hasEngine)('keeps silent on a function that a page or an outside file imports', () => {
    const layout = layoutWithoutEntryPoints();
    const projectRoot = path.join(workspace, 'packages/app');
    const facts = { modules: [{ file: 'src/used.ts', role: 'production' }] };
    const rowsWith = (
      importers: readonly string[],
      packagesInfo = loadPackages(projectRoot, layout),
    ) => {
      const { unused, needless } = withCallFacts(
        { ...facts, types: [], callables: [] },
        {
          projectRoot,
          packagesInfo,
          layout,
          frameworks: undefined,
          environment: process.env,
          importers,
        },
      );
      return [unused, needless].flat().length;
    };
    const page = path.join(projectRoot, 'index.html');
    const outside = path.join(workspace, 'packages/lib/src/outside.ts');
    writeFileSync(outside, "import * as all from '../../app/src/used';\nvoid all;\n");
    expect(rowsWith([])).toBe(2);
    expect(rowsWith([outside])).toBe(0);
    const command = path.join(projectRoot, 'cli');
    const packagesInfo = loadPackages(projectRoot, layout);
    const withBin = (bin: unknown) => ({
      ...packagesInfo,
      packages: packagesInfo.packages.map((entry) => ({ ...entry, manifest: { bin } })),
    });
    writeFileSync(
      command,
      "#!/usr/bin/env node\nimport * as all from './src/used.js';\nvoid all;\n",
    );
    expect(rowsWith([], withBin('./cli'))).toBe(0);
    expect(rowsWith([], withBin({ app: './cli', other: './other.js' }))).toBe(0);
    rmSync(command);
    writeFileSync(page, '<script type="module">void import("./src/used.js");</script>\n');
    expect(rowsWith([])).toBe(0);
  });
});
