import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type TypeScript from 'typescript';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { loadTypeScript, preEmitDiagnostics } from '../typescript-program.mts';
import { isRunFile } from '../../../../../shared/project-files/folders/entry-digests.mts';
import {
  typescript7Overrides,
  withTypescript7Config,
  withTypescript7Options,
} from './typescript7-config.mts';

const LEGACY = {
  strict: true,
  noEmit: true,
  skipLibCheck: true,
  types: [],
  lib: ['ES2022'],
  module: 'commonjs',
  target: 'ES5',
  moduleResolution: 'node',
  esModuleInterop: false,
  baseUrl: 'src',
  paths: { '@app/*': ['app/*'] },
};

let root: string;

beforeAll(() => {
  root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-typescript7-')));
  mkdirSync(path.join(root, 'src/lib'), { recursive: true });
  mkdirSync(path.join(root, 'src/app'), { recursive: true });
  writeFileSync(path.join(root, 'src/lib/answer.ts'), 'export const answer: number = 1;\n');
  writeFileSync(path.join(root, 'src/app/name.ts'), "export const name = 'app';\n");
  writeFileSync(
    path.join(root, 'src/main.ts'),
    "import { answer } from 'lib/answer';\nimport { name } from '@app/name';\n\n" +
      'export const text: string = answer;\nexport const label: number = name;\n',
  );
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function writeConfig(name: string, compilerOptions: Readonly<Record<string, unknown>>): string {
  const configPath = path.join(root, name);
  writeFileSync(configPath, JSON.stringify({ compilerOptions, include: ['src'] }));
  return configPath;
}

function withoutFallback(ts: typeof TypeScript): typeof TypeScript {
  return {
    ...ts,
    createProgram: () => {
      throw new Error('fell back to the JavaScript compiler');
    },
  };
}

describe('options TypeScript 7 removed', () => {
  it('maps baseUrl to paths and unsets the removed options, keeping the lowest target it knows', () => {
    const configPath = writeConfig('tsconfig.legacy.json', LEGACY);

    expect(typescript7Overrides(configPath)).toEqual({
      set: {
        paths: { '@app/*': [`${root}/src/app/*`], '*': [`${root}/src/*`] },
        target: 'ES2015',
        resolvePackageJsonExports: false,
        resolvePackageJsonImports: false,
      },
      unset: ['baseUrl', 'moduleResolution', 'esModuleInterop'],
    });
  });

  it('maps the removed options next to one only TypeScript 7 knows', () => {
    const configPath = writeConfig('tsconfig.checkers.json', { ...LEGACY, checkers: 4 });

    expect(typescript7Overrides(configPath)?.unset).toEqual([
      'baseUrl',
      'moduleResolution',
      'esModuleInterop',
    ]);
  });

  it('leaves configs alone that TypeScript 7 accepts or that it cannot express', () => {
    const modern = writeConfig('tsconfig.modern.json', { strict: true, module: 'esnext' });
    const amd = writeConfig('tsconfig.amd.json', { ...LEGACY, module: 'amd' });
    const outFile = writeConfig('tsconfig.out-file.json', { ...LEGACY, outFile: 'out.js' });

    expect([modern, amd, outFile].map((configPath) => typescript7Overrides(configPath))).toEqual([
      undefined,
      undefined,
      undefined,
    ]);
  });

  it('writes the mapped options only while the run lasts', async () => {
    const configPath = writeConfig('tsconfig.restored.json', LEGACY);
    const before = readFileSync(configPath, 'utf8');

    const seen = await withTypescript7Options(configPath, () =>
      Promise.resolve<unknown>(JSON.parse(readFileSync(configPath, 'utf8'))),
    );

    expect(seen).toEqual({
      compilerOptions: {
        ...LEGACY,
        baseUrl: null,
        paths: { '@app/*': [`${root}/src/app/*`], '*': [`${root}/src/*`] },
        target: 'ES2015',
        resolvePackageJsonExports: false,
        resolvePackageJsonImports: false,
        moduleResolution: null,
        esModuleInterop: null,
      },
      include: ['src'],
    });
    expect(readFileSync(configPath, 'utf8')).toBe(before);
  });

  it('names the translated config as a run file, so a listing skips it', () => {
    const configPath = writeConfig('tsconfig.translated.json', LEGACY);

    const added = withTypescript7Config(configPath, (project) => {
      expect(project).not.toBe(configPath);
      return readdirSync(root).filter((name) => name.includes('typescript7'));
    });

    expect(added.map((name) => isRunFile(name))).toEqual([true]);
    expect(readdirSync(root).filter((name) => name.includes('typescript7'))).toEqual([]);
  });

  it('gives runs of one config that overlap a translated config each', () => {
    const configPath = writeConfig('tsconfig.overlapping.json', LEGACY);

    const outer = withTypescript7Config(configPath, (project) => {
      const inner = withTypescript7Config(configPath, (other) => other);
      expect(inner).not.toBe(project);
      return existsSync(project);
    });

    expect(outer).toBe(true);
  });

  it('runs on the config as it is when the translated one cannot be written', () => {
    const configPath = writeConfig('tsconfig.unwritable.json', LEGACY);
    const taken = path.join(root, 'taken');
    mkdirSync(taken);

    expect(withTypescript7Config(configPath, (project) => project, taken)).toBe(configPath);
    expect(existsSync(taken)).toBe(true);
  });

  it('has no overrides for a config TypeScript cannot read or refuses', () => {
    const refused = writeConfig('tsconfig.refused.json', { ...LEGACY, nope: true });

    expect(typescript7Overrides(refused)).toBeUndefined();
    expect(typescript7Overrides(path.join(root, 'missing.json'))).toBeUndefined();
  });

  it('leaves a config it cannot rewrite as JSON to the run as it is', async () => {
    const configPath = path.join(root, 'tsconfig.commented.json');
    const text = `// legacy options\n${JSON.stringify({ compilerOptions: LEGACY, include: ['src'] })}`;
    writeFileSync(configPath, text);

    const seen = await withTypescript7Options(configPath, () =>
      Promise.resolve(readFileSync(configPath, 'utf8')),
    );

    expect(seen).toBe(text);
  });

  it('type checks such a project with TypeScript 7 instead of falling back', async () => {
    const configPath = writeConfig('tsconfig.native.json', LEGACY);
    const ts = loadTypeScript(PACKAGE_ROOT);

    const diagnostics = await preEmitDiagnostics({
      ts: withoutFallback(ts),
      engine: 'native',
      configPath,
      configName: undefined,
      projectRoot: root,
      projectNative: undefined,
    });

    expect(
      diagnostics.map(({ code, file, start }) => [
        code,
        file === undefined || start === undefined
          ? undefined
          : file.getLineAndCharacterOfPosition(start).line,
      ]),
    ).toEqual([
      [2322, 3],
      [2322, 4],
    ]);
  });
});
