import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { isJavaModule } from '../../builds/lint/lint-arguments.mts';
import type { CompilerSettings } from '../compile-sets/compiler-types.mts';
import type { CompileSet } from '../compile-sets/compile-sets.mts';

export type ArgumentSet = CompileSet & {
  readonly processors: readonly string[];
  readonly flags: readonly string[];
  readonly skipRoots: readonly string[] | undefined;
  readonly processorOutput: string;
};

function levelLines(compiler: CompilerSettings): string[] {
  if (compiler.release !== undefined) {
    return [`--release=${compiler.release}`];
  }
  return [
    ...(compiler.source === undefined ? [] : [`--source=${compiler.source}`]),
    ...(compiler.target === undefined ? [] : [`--target=${compiler.target}`]),
  ];
}

function lookupLines({ classpath: sourcePath, compiled = [], own, modular }: CompileSet): string[] {
  const classpath = [...sourcePath, ...compiled];
  const libraries = classpath.filter((entry) => !own.includes(entry) && existsSync(entry));
  const modules =
    modular === false ? [] : libraries.filter((entry) => modular === 'all' || isJavaModule(entry));
  const plain = classpath.filter((entry) => !modules.includes(entry));
  return [
    ...(modules.length === 0 ? [] : ['--module-path', modules.join(path.delimiter)]),
    ...['-classpath', plain.join(path.delimiter)],
  ];
}

export function writeArguments(work: string, set: ArgumentSet): string[] {
  const { name, sources, own, processors, compiler, test, flags, skipRoots, processorOutput } = set;
  if (sources.length === 0) {
    return [];
  }
  const classes = insideFolder(work, `classes/${name}`, 'Error Prone output');
  const generated = insideFolder(work, `generated/${name}`, 'Error Prone output');
  mkdirSync(classes, { recursive: true });
  mkdirSync(generated, { recursive: true });
  const lines = [
    ...['-d', classes, '-s', generated, ...lookupLines(set)],
    ...['-processorpath', processors.join(path.delimiter)],
    ...['-XDcompilePolicy=simple', '-XDaddTypeAnnotationsToSymbol=true'],
    ...['--should-stop=ifError=FLOW', '-Xmaxwarns', '1000000', '-Xmaxerrs', '1000000'],
    `--own-classes=${own.join(path.delimiter)}`,
    ...compiler.compilerArgs.map((argument) => `--project-arg=${argument}`),
    ...levelLines(compiler),
    ...(compiler.encoding === undefined ? [] : ['-encoding', compiler.encoding]),
    ...flags.map((flag) => `--errorprone-flag=${flag}`),
    ...(skipRoots === undefined
      ? []
      : ['--skip-generated', ...skipRoots.map((root) => `--generated-root=${root}`)]),
    `--processor-output=${processorOutput}`,
    ...(test ? ['--test-only'] : []),
    '--sources',
    ...sources,
  ];
  const file = insideFolder(work, `${name}.args`, 'Error Prone argument file');
  writeFileSync(file, lines.map((line) => `${line}\n`).join(''), 'utf8');
  return [file];
}
