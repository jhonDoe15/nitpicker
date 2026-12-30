import { readFileSync, rmSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { createProject } from '../test-support/oxlint-project.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { stageConfigOptions, type StageConfigOptions } from './oxlint-paths.mts';
import { directiveComments } from './oxlint-inline-config.mts';
import { neutralizeInlineConfig } from './oxlint-directives.mts';

const roots: string[] = [];
const UNSET: unknown = parseJson('null');

function writtenOptions({ compilerOptions, unset }: StageConfigOptions): {
  readonly paths?: unknown;
  readonly [option: string]: unknown;
} {
  return { ...compilerOptions, ...Object.fromEntries(unset.map((option) => [option, UNSET])) };
}

function optionsFor(
  files: Readonly<Record<string, string>>,
  config: Readonly<Record<string, unknown>>,
) {
  const root = createProject('nitpicker-oxlint-paths-test-', files);
  roots.push(root);
  return {
    root,
    options: writtenOptions(
      stageConfigOptions(config, path.join(root, 'tsconfig.nitpicker.json'), root),
    ),
  };
}

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

describe('stageConfigOptions', () => {
  it('gives the lint stage the defaults of a project below TypeScript 6', () => {
    const { options } = optionsFor(
      { 'node_modules/typescript/package.json': '{"version":"5.9.3"}' },
      { compilerOptions: {} },
    );

    expect(options).toEqual({
      types: ['*'],
      module: 'preserve',
      resolvePackageJsonExports: false,
      resolvePackageJsonImports: false,
      useDefineForClassFields: false,
    });
  });

  it('unsets a rootDir inside the project', () => {
    const { options } = optionsFor({}, { compilerOptions: { rootDir: 'src' } });

    expect(options['rootDir']).toEqual(UNSET);
  });

  it('unsets the output folder too when rootDir reaches sibling packages', () => {
    const { options } = optionsFor({}, { compilerOptions: { rootDir: '../', outDir: 'dist' } });

    expect(options).toMatchObject({ rootDir: UNSET, outDir: UNSET, declarationDir: UNSET });
  });

  it('rewrites paths relative to a dot baseUrl and unsets baseUrl', () => {
    const { root, options } = optionsFor(
      {},
      { compilerOptions: { baseUrl: '.', paths: { '@/*': ['src/*'] } } },
    );

    expect(options).toEqual({
      baseUrl: UNSET,
      paths: { '@/*': [`${root}/src/*`], '*': [`${root}/*`] },
    });
  });

  it('rewrites paths relative to a nested baseUrl', () => {
    const { root, options } = optionsFor(
      {},
      { compilerOptions: { baseUrl: 'src', paths: { '@lib/*': ['./lib/*', 'shared/*'] } } },
    );

    expect(options.paths).toEqual({
      '@lib/*': [`${root}/src/lib/*`, `${root}/src/shared/*`],
      '*': [`${root}/src/*`],
    });
  });

  it('maps bare imports through baseUrl when no paths are set', () => {
    const { root, options } = optionsFor({}, { compilerOptions: { baseUrl: 'src' } });

    expect(options).toEqual({ baseUrl: UNSET, paths: { '*': [`${root}/src/*`] } });
  });

  it('follows an extends chain through another folder', () => {
    const { root, options } = optionsFor(
      {
        'tsconfig.json': JSON.stringify({ extends: './config/base.json' }),
        'config/base.json': JSON.stringify({
          compilerOptions: {
            types: [],
            lib: ['ES2022'],
            baseUrl: '../src',
            paths: { '@/*': ['*'] },
          },
        }),
      },
      { extends: './tsconfig.json', compilerOptions: { strict: true } },
    );

    expect(options).toEqual({
      baseUrl: UNSET,
      paths: { '@/*': [`${root}/src/*`], '*': [`${root}/src/*`] },
    });
  });

  it('leaves paths without a baseUrl untouched', () => {
    const { options } = optionsFor({}, { compilerOptions: { paths: { '@/*': ['./src/*'] } } });

    expect(options).toEqual({});
  });

  it('keeps a project catch-all mapping and falls back to baseUrl after it', () => {
    const { root, options } = optionsFor(
      {},
      { compilerOptions: { baseUrl: '.', paths: { '*': ['types/*'] } } },
    );

    expect(options.paths).toEqual({ '*': [`${root}/types/*`, `${root}/*`] });
  });

  it('passes malformed path entries through for tsgolint to report', () => {
    const { root, options } = optionsFor(
      {},
      { compilerOptions: { baseUrl: '.', paths: { '@/*': 'src/*', 'ok/*': ['ok/*', 1] } } },
    );

    expect(options.paths).toEqual({
      '@/*': 'src/*',
      'ok/*': [`${root}/ok/*`, 1],
      '*': [`${root}/*`],
    });
  });

  it('leaves a malformed paths value alone', () => {
    const { options } = optionsFor({}, { compilerOptions: { baseUrl: '.', paths: ['src/*'] } });

    expect(options).toEqual({ baseUrl: UNSET });
  });

  it('fails naming the config when TypeScript cannot read it', () => {
    expect(() => optionsFor({}, { extends: './missing.json' })).toThrow(
      /Lint TypeScript config .*tsconfig\.nitpicker\.json is invalid: .*missing\.json/u,
    );
  });

  it('unsets rootDir and moves rootDirs inside the project into the stage', () => {
    const root = createProject('nitpicker-oxlint-paths-test-', {});
    roots.push(root);
    const outside = path.join(path.dirname(root), 'shared');
    const config = { compilerOptions: { rootDir: 'src', rootDirs: ['.', 'gen', outside] } };

    expect(
      writtenOptions(
        stageConfigOptions(config, path.join(root, 'tsconfig.nitpicker.json'), '/stage'),
      ),
    ).toEqual({ rootDir: null, rootDirs: ['/stage', '/stage/gen', outside] });
  });

  it('turns off isolatedDeclarations and unsets options TypeScript 7 removed', () => {
    const { options } = optionsFor(
      {},
      {
        compilerOptions: {
          isolatedDeclarations: true,
          declaration: true,
          target: 'es5',
          module: 'umd',
          moduleResolution: 'node',
          downlevelIteration: false,
          outFile: 'out.js',
          esModuleInterop: false,
          allowSyntheticDefaultImports: false,
          alwaysStrict: false,
        },
      },
    );

    expect(options).toEqual({
      isolatedDeclarations: false,
      resolvePackageJsonExports: false,
      resolvePackageJsonImports: false,
      target: null,
      module: null,
      moduleResolution: null,
      downlevelIteration: null,
      outFile: null,
      esModuleInterop: null,
      allowSyntheticDefaultImports: null,
      alwaysStrict: null,
    });
  });

  it('keeps supported option values', () => {
    const { options } = optionsFor(
      {},
      {
        compilerOptions: {
          isolatedDeclarations: false,
          target: 'es2015',
          module: 'commonjs',
          moduleResolution: 'bundler',
          esModuleInterop: true,
          alwaysStrict: true,
        },
      },
    );

    expect(options).toEqual({});
  });

  it('leaves out type definitions that do not resolve', () => {
    const { options } = optionsFor(
      { 'node_modules/@types/present/index.d.ts': 'export {};\n' },
      { compilerOptions: { types: ['present', 'missing'] } },
    );

    expect(options).toEqual({ types: ['present'] });
  });

  it('keeps types when every entry resolves', () => {
    const { options } = optionsFor(
      { 'node_modules/@types/present/index.d.ts': 'export {};\n' },
      { compilerOptions: { types: ['present'] } },
    );

    expect(options).toEqual({});
  });

  it('lists the type definition files that only the project resolves', () => {
    const root = createProject('nitpicker-oxlint-paths-test-', {
      'node_modules/@types/present/index.d.ts': 'export {};\n',
    });
    const stage = createProject('nitpicker-oxlint-paths-stage-', {});
    roots.push(root, stage);

    const staged = stageConfigOptions(
      { compilerOptions: { types: ['present'] } },
      path.join(root, 'tsconfig.nitpicker.json'),
      stage,
    );

    expect([staged.compilerOptions, staged.typeFiles]).toEqual([
      { types: [] },
      [`${root.replaceAll('\\', '/')}/node_modules/@types/present/index.d.ts`],
    ]);
  });
});

describe('directiveComments', () => {
  const directive = (comment: string, extra: Record<string, unknown>) => ({
    comment,
    start: 0,
    isEslint: true,
    line: 1,
    column: 1,
    ...extra,
  });

  it('skips a comment that only mentions the linter', () => {
    expect(directiveComments('// eslint is great\nexport {};\n', 'a.ts')).toEqual([]);
  });

  it('neutralizes the first character of a directive written without a space', () => {
    expect(directiveComments('//eslint-disable-line no-debugger\ndebugger;\n', 'a.ts')).toEqual([
      directive('//eslint-disable-line no-debugger', {
        keywordEnd: 2 + 'eslint-disable-line'.length,
        neutralizedAt: 2,
        neutralizer: '_',
        neutralizedLocation: '1:3',
      }),
    ]);
  });

  it('neutralizes the space of a directive written with one', () => {
    expect(directiveComments('// oxlint-disable-line no-debugger\ndebugger;\n', 'a.ts')).toEqual([
      directive('// oxlint-disable-line no-debugger', {
        keywordEnd: 3 + 'oxlint-disable-line'.length,
        neutralizedAt: 2,
        neutralizer: '\uFEFF',
        neutralizedLocation: '1:3',
        isEslint: false,
      }),
    ]);
  });

  it('finds directives in a JSX file around its text', () => {
    const text = 'export const a = <b>hi {/* eslint-disable-line */}</b>;\n';

    expect(directiveComments(text, 'a.tsx').map(({ line, column }) => [line, column])).toEqual([
      [1, 25],
    ]);
  });

  it('reads no directive in JSX text, after a tag, an expression or a line break', () => {
    const text = [
      'export const v = <div>// eslint-disable-line nitpicker/x',
      '  // eslint-disable-line nitpicker/x',
      '  {1} /* eslint-disable */ {/* eslint-enable */}',
      '</div>;',
    ].join('\n');

    expect(directiveComments(text, 'a.tsx').map(({ line, column }) => [line, column])).toEqual([
      [3, 29],
    ]);
  });
});

describe('neutralizeInlineConfig', () => {
  it('neutralizes oxlint directives without reporting them as ignored config', () => {
    const root = createProject('nitpicker-oxlint-directives-', {
      'a.ts': '// oxlint-disable-next-line no-debugger\ndebugger;\n',
    });
    const stage = createProject('nitpicker-oxlint-directives-stage-', {});
    roots.push(root, stage);
    symlinkSync(path.join(root, 'a.ts'), path.join(stage, 'a.ts'));

    const { results, neutralized } = neutralizeInlineConfig(stage, root, ['a.ts']);

    expect([results, [...neutralized]]).toEqual([[], [['a.ts', new Set(['1:3'])]]]);
    expect(readFileSync(path.join(stage, 'a.ts'), 'utf8')).toBe(
      '//\uFEFFoxlint-disable-next-line no-debugger\ndebugger;\n',
    );
  });
});
