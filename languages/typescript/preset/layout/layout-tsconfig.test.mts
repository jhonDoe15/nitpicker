import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { fieldsOf, parseJson } from '../../../../shared/values/readers.mts';
import { linkPolicyFile as untypedLinkPolicyFile } from '../../../../core/tooling/policy-links.mts';
import { readDefaultTsconfig } from './test-support/layout-readers.mts';
import { customLayout, defaults, temporaryProject } from './test-support/layout-config-loading.mts';
import {
  parseTsconfig,
  resolveLayout,
  sortedUnique,
  tsconfigTransform as layoutTransformFor,
} from './test-support/layout-views.mts';

const linkPolicyFile: (
  source: string,
  target: string,
  transform: (text: string, targetPath: string) => string,
) => { readonly targetPath: string; remove(): void } = untypedLinkPolicyFile;

describe('layout-aware tsconfig', () => {
  const defaultLayout = resolveLayout();
  it('copy the shipped tsconfig, rewritten for the layout, when the project has none', () => {
    const projectRoot = temporaryProject({});
    const shipped = readFileSync(path.join(defaults, 'tsconfig.quality.json'), 'utf8');
    const target = path.join(projectRoot, '.nitpicker-diff-tsconfig.json');
    expect(layoutTransformFor('tsconfig.quality.json', defaultLayout)(shipped, target)).toBe(
      shipped,
    );
    const custom = parseTsconfig(
      layoutTransformFor('tsconfig.quality.json', customLayout)(shipped, target),
    );
    expect(custom.include).toEqual(['lib/**/*', 'spec/**/*', 'vitest*.ts']);
  });
  it('extend the project tsconfig with the policy flags for type checking', () => {
    const projectRoot = temporaryProject({ 'tsconfig.json': '{}' });
    const transform = layoutTransformFor('tsconfig.quality.json', customLayout);
    const shipped = readFileSync(path.join(defaults, 'tsconfig.quality.json'), 'utf8');
    const layered = parseTsconfig(transform(shipped, path.join(projectRoot, '.nitpicker-x.json')));
    expect(layered.extends).toBe('./tsconfig.json');
    expect(layered.compilerOptions).toEqual({
      allowJs: true,
      composite: false,
      isolatedDeclarations: false,
      noCheck: false,
      noEmit: true,
      skipLibCheck: true,
      tsBuildInfoFile: null,
      strict: true,
      noImplicitAny: true,
      strictNullChecks: true,
      strictFunctionTypes: true,
      strictBindCallApply: true,
      strictPropertyInitialization: true,
      noImplicitThis: true,
      useUnknownInCatchVariables: true,
      alwaysStrict: true,
      noImplicitReturns: true,
      noFallthroughCasesInSwitch: true,
      noUncheckedIndexedAccess: true,
      exactOptionalPropertyTypes: true,
      noPropertyAccessFromIndexSignature: true,
      noUncheckedSideEffectImports: true,
      forceConsistentCasingInFileNames: true,
    });
    expect(layered.compilerOptions).not.toHaveProperty('module');
    expect(layered.compilerOptions).not.toHaveProperty('jsx');
    expect(layered.include).toEqual(['lib/**/*', 'spec/**/*', 'vitest*.ts']);
    expect(sortedUnique(layered.exclude)).toEqual([
      '**/node_modules/**',
      'build/**',
      'coverage/**',
      'dist/**',
      'generated/**',
      'lib/legacy/**',
      'reports/quality/**',
      'target/**',
    ]);
  });
  describe('over a solution-style project tsconfig', () => {
    const appConfig = `{
      // Bundler mode
      "compilerOptions": { "jsx": "react-jsx", "module": "ESNext", "moduleResolution": "bundler" },
      "include": ["src"]
    }`;
    const nodeConfig =
      '{ "compilerOptions": { "module": "ESNext" }, "include": ["vite.config.ts"] }';
    const solution = (...paths: string[]) =>
      JSON.stringify({ files: [], references: paths.map((reference) => ({ path: reference })) });
    function layeredFor(files: Readonly<Record<string, string>>, name = 'tsconfig.quality.json') {
      const projectRoot = temporaryProject(files);
      mkdirSync(path.join(projectRoot, 'src'));
      writeFileSync(path.join(projectRoot, 'src', 'main.ts'), 'export {};\n');
      const shipped = readFileSync(path.join(defaults, name), 'utf8');
      const target = path.join(projectRoot, '.nitpicker-x.json');
      const layered = layoutTransformFor(name, defaultLayout)(shipped, target);
      writeFileSync(target, layered);
      return { layered: parseTsconfig(layered), target };
    }
    it('extends the referenced config that includes the source roots, so its compiler options apply', () => {
      const { layered, target } = layeredFor({
        'tsconfig.json': solution('./tsconfig.node.json', './tsconfig.app.json'),
        'tsconfig.app.json': appConfig,
        'tsconfig.node.json': nodeConfig,
      });

      expect(layered.extends).toBe('./tsconfig.app.json');
      const parsed = ts.getParsedCommandLineOfConfigFile(
        target,
        {},
        { ...ts.sys, onUnRecoverableConfigFileDiagnostic: () => undefined },
      );
      expect(parsed?.options.jsx).toBe(ts.JsxEmit.ReactJSX);
    });
    it('follows a reference to a directory, for the mutation tsconfig too', () => {
      const projectRoot = temporaryProject({ 'tsconfig.json': solution('./app') });
      mkdirSync(path.join(projectRoot, 'app'));
      mkdirSync(path.join(projectRoot, 'src'));
      writeFileSync(path.join(projectRoot, 'src', 'main.ts'), 'export {};\n');
      writeFileSync(
        path.join(projectRoot, 'app', 'tsconfig.json'),
        appConfig.replace('"src"', '"../src"'),
      );
      const shipped = readFileSync(path.join(defaults, 'tsconfig.stryker.json'), 'utf8');

      const mutation = parseTsconfig(
        layoutTransformFor('tsconfig.stryker.json', defaultLayout)(
          shipped,
          path.join(projectRoot, '.nitpicker-x.json'),
        ),
      );

      expect(mutation.extends).toBe('./app/tsconfig.json');
    });
    it.each([
      [
        'no reference includes a source root',
        { 'tsconfig.json': solution('./tsconfig.node.json'), 'tsconfig.node.json': nodeConfig },
      ],
      ['the referenced file is missing', { 'tsconfig.json': solution('./tsconfig.app.json') }],
      [
        'the project config has compiler options of its own',
        {
          'tsconfig.json': JSON.stringify({
            compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
            references: [{ path: './tsconfig.app.json' }],
          }),
          'tsconfig.app.json': appConfig,
        },
      ],
    ])('keeps extending the project tsconfig when %s', (_name, files) => {
      expect(layeredFor(files).layered.extends).toBe('./tsconfig.json');
    });
  });
  it('turn isolatedDeclarations off next to allowJs, for TypeScript and JavaScript layouts', () => {
    const projectRoot = temporaryProject({
      'tsconfig.json': '{"compilerOptions":{"declaration":true,"isolatedDeclarations":true}}',
    });
    const target = path.join(projectRoot, '.nitpicker-x.json');
    const cases = [customLayout, { ...customLayout, javascript: true }].flatMap((layout) =>
      ['tsconfig.quality.json', 'tsconfig.stryker.json'].map((name) => ({ layout, name })),
    );
    expect(
      cases.map(({ layout, name }) => {
        const shipped = readFileSync(path.join(defaults, name), 'utf8');
        const { extends: parent, compilerOptions } = parseTsconfig(
          layoutTransformFor(name, layout)(shipped, target),
        );
        const { isolatedDeclarations } = compilerOptions;
        return [parent, isolatedDeclarations];
      }),
    ).toEqual(cases.map(() => ['./tsconfig.json', false]));
  });
  it('type-check mutants with the policy compiler options on top of the project tsconfig', () => {
    const projectRoot = temporaryProject({ 'tsconfig.json': '{}' });
    const shipped = readFileSync(path.join(defaults, 'tsconfig.stryker.json'), 'utf8');
    const target = path.join(projectRoot, '.nitpicker-x.json');
    const strict = parseTsconfig(
      layoutTransformFor('tsconfig.stryker.json', defaultLayout)(shipped, target),
    );
    expect(strict.extends).toBe('./tsconfig.json');
    const {
      skipLibCheck,
      noImplicitReturns,
      noFallthroughCasesInSwitch,
      noUncheckedIndexedAccess,
      strict: strictOption,
    } = strict.compilerOptions;
    expect({
      skipLibCheck,
      strict: strictOption,
      noImplicitReturns,
      noFallthroughCasesInSwitch,
      noUncheckedIndexedAccess,
    }).toEqual({
      skipLibCheck: true,
      strict: true,
      noImplicitReturns: true,
      noFallthroughCasesInSwitch: true,
      noUncheckedIndexedAccess: true,
    });
    expect(strict.compilerOptions).not.toHaveProperty('module');
    const relaxed = layoutTransformFor('tsconfig.stryker.json', defaultLayout, {
      strictMutants: false,
    })(shipped, target);
    expect(parseJson(relaxed)).toEqual({
      extends: './tsconfig.json',
      compilerOptions: { isolatedDeclarations: false, noCheck: false, skipLibCheck: true },
    });
  });
  it('ship the mutation tsconfig with the same indexing and return checks as the type check', () => {
    const quality = readDefaultTsconfig('tsconfig.quality.json').compilerOptions;
    const stryker = readDefaultTsconfig('tsconfig.stryker.json').compilerOptions;
    const options = [
      'strict',
      'noImplicitReturns',
      'noFallthroughCasesInSwitch',
      'noUncheckedIndexedAccess',
    ];
    expect(options.map((option) => stryker[option])).toEqual(
      options.map((option) => quality[option]),
    );
  });
  it('drop only the extra strictness from the shipped mutation tsconfig when relaxed', () => {
    const projectRoot = temporaryProject({});
    const shipped = readFileSync(path.join(defaults, 'tsconfig.stryker.json'), 'utf8');
    const target = path.join(projectRoot, '.nitpicker-x.json');
    const relaxed = parseTsconfig(
      layoutTransformFor('tsconfig.stryker.json', customLayout, { strictMutants: false })(
        shipped,
        target,
      ),
    );
    const { noImplicitReturns, noFallthroughCasesInSwitch, noUncheckedIndexedAccess, ...kept } =
      readDefaultTsconfig('tsconfig.stryker.json').compilerOptions;
    expect([noImplicitReturns, noFallthroughCasesInSwitch, noUncheckedIndexedAccess]).toEqual([
      true,
      true,
      true,
    ]);
    expect(relaxed.compilerOptions).toEqual(kept);
    expect(relaxed.include).toEqual(['lib/**/*', 'spec/**/*', 'stryker.vitest.config.ts']);
  });
  it.each([
    [
      'removing ?. from an indexed access',
      'export const text = (rows: { text: string }[]): string | undefined => rows[0]?.text;\n',
      'export const text = (rows: { text: string }[]): string | undefined => rows[0].text;\n',
    ],
    [
      'removing a default branch that returns undefined',
      "export const label = (kind: string): string | undefined => {\n  switch (kind) {\n    case 'a':\n      return 'A';\n    default:\n      return undefined;\n  }\n};\n",
      "export const label = (kind: string): string | undefined => {\n  switch (kind) {\n    case 'a':\n      return 'A';\n    default:\n  }\n};\n",
    ],
  ])(
    'reject a mutant made by %s as a compile error, while the original compiles',
    (_name, original, mutant) => {
      const projectTsconfig = JSON.stringify({
        compilerOptions: {
          target: 'ES2022',
          module: 'ESNext',
          moduleResolution: 'Bundler',
          lib: ['ES2022'],
          types: [],
        },
        include: ['src'],
      });
      const compileErrors = (source: string, options: { readonly strictMutants: boolean }) => {
        const projectRoot = temporaryProject({ 'tsconfig.json': projectTsconfig });
        mkdirSync(path.join(projectRoot, 'src'));
        writeFileSync(path.join(projectRoot, 'src', 'mutated.ts'), source);
        const shipped = readFileSync(path.join(defaults, 'tsconfig.stryker.json'), 'utf8');
        const configPath = path.join(projectRoot, 'tsconfig.stryker.json');
        writeFileSync(
          configPath,
          layoutTransformFor('tsconfig.stryker.json', defaultLayout, options)(shipped, configPath),
        );
        const parsed = ts.getParsedCommandLineOfConfigFile(
          configPath,
          {},
          { ...ts.sys, onUnRecoverableConfigFileDiagnostic: () => undefined },
        );
        return ts.getPreEmitDiagnostics(
          ts.createProgram(parsed?.fileNames ?? [], parsed?.options ?? {}),
        );
      };

      expect(compileErrors(original, { strictMutants: true })).toEqual([]);
      expect(compileErrors(mutant, { strictMutants: true })).not.toEqual([]);
      expect(compileErrors(mutant, { strictMutants: false })).toEqual([]);
    },
  );
  it('link through a real policy file installs the layered tsconfig', () => {
    const projectRoot = temporaryProject({ 'tsconfig.json': '{}' });
    const linked = linkPolicyFile(
      path.join(defaults, 'tsconfig.quality.json'),
      path.join(projectRoot, '.nitpicker-diff-tsconfig.json'),
      layoutTransformFor('tsconfig.quality.json', defaultLayout),
    );
    try {
      expect(parseTsconfig(readFileSync(linked.targetPath, 'utf8')).extends).toBe(
        './tsconfig.json',
      );
    } finally {
      linked.remove();
    }
  });
});

describe('layout-aware tsconfig in a workspace package without its own tsconfig', () => {
  const shipped = readFileSync(path.join(defaults, 'tsconfig.quality.json'), 'utf8');
  const generatedFile = (root: Readonly<Record<string, unknown>>, repository = true) => {
    const workspace = temporaryProject({
      'tsconfig.json': JSON.stringify(root),
      'packages/app/package.json': '{}',
      ...(repository ? { '.git/HEAD': 'ref: refs/heads/main\n' } : {}),
    });
    const target = path.join(workspace, 'packages/app/.nitpicker-diff-tsconfig.json');
    writeFileSync(
      target,
      layoutTransformFor('tsconfig.quality.json', resolveLayout())(shipped, target),
    );
    return target;
  };
  const generated = (root: Readonly<Record<string, unknown>>, repository = true) =>
    readFileSync(generatedFile(root, repository), 'utf8');

  it('extends the workspace tsconfig that includes the package', () => {
    const layered = parseTsconfig(
      generated({ include: ['packages/*/src'], compilerOptions: { jsx: 'react-jsx' } }),
    );

    expect(layered.extends).toBe('../../tsconfig.json');
    expect(layered.include).toEqual(parseTsconfig(shipped).include);
    expect(layered.compilerOptions['strict']).toBe(true);
  });

  it('checks the package with the options of the workspace tsconfig', () => {
    const target = generatedFile({
      include: ['packages'],
      compilerOptions: { jsx: 'react-jsx', lib: ['DOM', 'ES2024'] },
    });
    const parsed = ts.getParsedCommandLineOfConfigFile(
      target,
      {},
      { ...ts.sys, onUnRecoverableConfigFileDiagnostic: () => undefined },
    );

    expect(parsed?.options.jsx).toBe(ts.JsxEmit.ReactJSX);
    expect(parsed?.options.lib).toEqual(['lib.dom.d.ts', 'lib.es2024.d.ts']);
  });

  it('keeps the shipped tsconfig when the workspace tsconfig does not include the package', () => {
    const layered = parseTsconfig(
      generated({ include: ['scripts/**/*'], compilerOptions: { jsx: 'react-jsx' } }),
    );

    expect(layered.extends).toBeUndefined();
  });

  it.each([['packages/app'], ['**/app/**'], ['packages/**']])(
    'keeps the shipped tsconfig when the workspace tsconfig excludes the package with %s',
    (exclude) => {
      const layered = parseTsconfig(generated({ include: ['packages/*'], exclude: [exclude] }));

      expect(layered.extends).toBeUndefined();
    },
  );

  it('looks for a workspace tsconfig only inside a repository', () => {
    const layered = parseTsconfig(generated({ include: ['packages/*/src'] }, false));

    expect(layered.extends).toBeUndefined();
  });

  it('unsets the emit layout options the workspace tsconfig sets for the whole workspace', () => {
    const layered = parseTsconfig(
      generated({ include: ['packages'], compilerOptions: { composite: true, rootDir: '.' } }),
    );

    const { composite, rootDir, declarationDir } = layered.compilerOptions;

    expect({ composite, rootDir, declarationDir }).toEqual({
      composite: false,
      rootDir: null,
      declarationDir: null,
    });
  });

  it('drops the file list of the workspace tsconfig', () => {
    const layered = parseJson(generated({ files: ['setup.ts'], include: ['packages'] }));

    const { extends: extended, files } = fieldsOf(layered);

    expect({ extended, files }).toEqual({ extended: '../../tsconfig.json', files: [] });
  });
});
