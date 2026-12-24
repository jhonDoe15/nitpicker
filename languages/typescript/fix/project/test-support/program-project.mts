import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { type ExtractEnv, extractEnv } from '../extract/typed/extract-types.mts';
import type { FixContext, Project } from '../typed/project-types.mts';

type Files = Readonly<Record<string, string>>;

const ts = typescriptApi();
const ROOT = '/memory-project';
const OPTIONS: TypeScript.CompilerOptions = {
  allowJs: true,
  noEmit: true,
  noLib: true,
  target: ts.ScriptTarget.ESNext,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.Bundler,
};

function absolute(name: string): string {
  return path.posix.join(ROOT, name);
}

function hostOf(files: Files): TypeScript.LanguageServiceHost {
  const texts = new Map(Object.entries(files).map(([name, text]) => [absolute(name), text]));
  return {
    getScriptFileNames: () => [...texts.keys()],
    getScriptVersion: () => '0',
    getScriptSnapshot(file) {
      const text = texts.get(file);
      return text === undefined ? undefined : ts.ScriptSnapshot.fromString(text);
    },
    getCurrentDirectory: () => ROOT,
    getCompilationSettings: () => OPTIONS,
    getDefaultLibFileName: () => 'lib.d.ts',
    fileExists: (file) => texts.has(file),
    readFile: (file) => texts.get(file),
  };
}

export function memoryProject(files: Files): Project {
  const host = hostOf(files);
  const service = ts.createLanguageService(host);
  const program = service.getProgram();
  if (program === undefined) {
    throw new TypeError('The language service did not create a program');
  }
  const names = Object.keys(files);
  function nameOf(file: string): string | undefined {
    const name = path.posix.relative(ROOT, file);
    return names.includes(name) ? name : undefined;
  }
  return {
    ts,
    projectRoot: ROOT,
    service,
    program,
    absolute,
    names,
    nameOf,
    read: (name) => files[name],
    has: (name) => names.includes(name),
    sourceFile: (name) => program.getSourceFile(absolute(name)),
    resolve(specifier, from) {
      const found = ts.resolveModuleName(specifier, absolute(from), OPTIONS, host).resolvedModule;
      return found === undefined ? undefined : nameOf(found.resolvedFileName);
    },
    lineOf: (name, offset) => (files[name] ?? '').slice(0, offset).split('\n').length,
    dispose: () => {
      service.dispose();
    },
  };
}

export function memoryContext(
  project: Project,
  accepts: (name: string) => boolean = () => true,
): FixContext {
  return {
    projectRoot: project.projectRoot,
    files: project.names.map((name) => ({ path: name })),
    read: project.read,
    accepts,
  };
}

export function sourceFileOf(project: Project, name: string): TypeScript.SourceFile {
  const sourceFile = project.sourceFile(name);
  if (sourceFile === undefined) {
    throw new TypeError(`${name} is not in the project`);
  }
  return sourceFile;
}

export function functionsIn(
  sourceFile: TypeScript.SourceFile,
): [TypeScript.FunctionDeclaration, TypeScript.FunctionDeclaration] {
  const [first, second] = sourceFile.statements.filter((node) => ts.isFunctionDeclaration(node));
  if (first === undefined || second === undefined) {
    throw new TypeError('The source needs two functions');
  }
  return [first, second];
}

export type MemoryExtract = {
  readonly env: ExtractEnv;
  readonly units: [TypeScript.FunctionDeclaration, TypeScript.FunctionDeclaration];
};

export function memoryExtract(source: string, name = 'src/a.ts'): MemoryExtract {
  const project = memoryProject({ [name]: source });
  const sourceFile = sourceFileOf(project, name);
  const env: ExtractEnv = extractEnv({
    project,
    context: memoryContext(project),
    sourceFile,
    path: name,
    checker: project.program.getTypeChecker(),
  });
  return { env, units: functionsIn(sourceFile) };
}
