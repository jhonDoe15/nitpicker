import { fieldOf } from '../../../../shared/values/readers.mts';
import { codeExtensionNames } from '../layout.mts';
import { typecheckProgramRoots } from '../modules/program-reach/program-roots.mts';
import { holdsProgram, programReachRoots } from '../modules/program-reach/workspace-reach.mts';
import { withoutTypecheckCarrier } from './compiler/typecheck-carrier.mts';
import { type Compilers, type Sizing, sizingOf } from './compiler/program-sizes.mts';
import { compiledInRunner, typecheckServed } from '../modules/program-reach/served-typecheck.mts';
import { sharedTypedServer } from '../../../../shared/engine/typed-server/typed-server.mts';

type ProgramRoots = (projectRoot: string) => readonly string[];
const TYPECHECK = 'typescript-typecheck';
const OTHER_COMPILER: Compilers = 'other';
const PROGRAM_ROOTS = new Map<string, ProgramRoots>([[TYPECHECK, typecheckProgramRoots]]);

const COMPILED_IN_RUNNER = new Set(['structure', TYPECHECK]);

type MemoryScale = {
  perThousandFilesMegabytes: number;
  baseMegabytes?: number;
  extensions: readonly string[];
  isExcluded?: (relative: string) => boolean;
  roots?: ProgramRoots;
  programMegabytes?: number;
  programInChildren?: true;
  holdsProgram?: (projectRoot: string) => boolean;
  inProject?: (projectRoot: string) => MemoryScale | undefined;
};

function withProgramRoots<Scale>(analyzerName: string, scale: Scale): Scale {
  const roots = PROGRAM_ROOTS.get(analyzerName);
  return scale === undefined || scale === null || roots === undefined ? scale : { ...scale, roots };
}

export function withSizeScales<
  Analyzer extends { readonly name: string; timeoutScale?: unknown; memoryScale?: MemoryScale },
>(analyzer: Analyzer, environment: Environment, isExcluded?: MemoryScale['isExcluded']): Analyzer {
  const timeoutScale = withProgramRoots(analyzer.name, analyzer.timeoutScale);
  const memoryScale = withoutExcluded(memoryScaleOf(analyzer.name, environment), isExcluded);
  return {
    ...analyzer,
    ...(timeoutScale === undefined ? {} : { timeoutScale }),
    ...(memoryScale === undefined ? {} : { memoryScale }),
  };
}

function withoutExcluded(
  scale: MemoryScale | undefined,
  isExcluded: MemoryScale['isExcluded'],
): MemoryScale | undefined {
  if (scale === undefined || isExcluded === undefined) {
    return scale;
  }
  const { inProject } = scale;
  return {
    ...scale,
    isExcluded,
    ...(inProject === undefined
      ? {}
      : { inProject: (projectRoot) => withoutExcluded(inProject(projectRoot), isExcluded) }),
  };
}

type Environment = Readonly<Record<string, string | undefined>>;

function programScale(analyzerName: string, sizing: Sizing, shared: boolean): Partial<MemoryScale> {
  if (sizing.program === undefined || (shared && analyzerName === 'structure')) {
    return {};
  }
  return {
    roots: programReachRoots,
    holdsProgram,
    programMegabytes: sizing.program,
    ...(sizing.programInChildren === undefined ? {} : { programInChildren: true }),
  };
}

export function memoryScaleOf(
  analyzerName: string,
  environment: Environment,
  compilers: Compilers = 'tsrs',
): MemoryScale | undefined {
  const sizing = sizingOf(analyzerName, compilers);
  if (sizing === undefined) {
    return undefined;
  }
  const local = {
    perThousandFilesMegabytes: sizing.perThousandFiles,
    baseMegabytes: sizing.base,
    extensions: codeExtensionNames,
  };
  const shared = sharedTypedServer(environment) !== undefined;
  const scale = { ...local, ...programScale(analyzerName, sizing, shared) };
  if (!COMPILED_IN_RUNNER.has(analyzerName)) {
    return scale;
  }
  return {
    ...scale,
    inProject(projectRoot) {
      if (compilers !== OTHER_COMPILER && compiledInRunner(projectRoot)) {
        return memoryScaleOf(analyzerName, environment, OTHER_COMPILER);
      }
      return shared && analyzerName === TYPECHECK && typecheckServed(projectRoot) ? local : scale;
    },
  };
}

function typechecksOwnProgram(settings: unknown): boolean {
  return fieldOf(settings, 'engine') === 'project' || fieldOf(settings, 'project') !== undefined;
}

export function withOwnTypecheckProgram<
  Analyzer extends { readonly name: string; memoryScale?: MemoryScale },
>(analyzer: Analyzer, settings: unknown): Analyzer {
  return analyzer.name === TYPECHECK && typechecksOwnProgram(settings)
    ? withoutTypecheckCarrier(withOtherCompilerSizes(analyzer, {}))
    : analyzer;
}

/** Sizes an analyzer for a compiler other than tsrs, which needs several times the memory for one program. */
export function withOtherCompilerSizes<
  Analyzer extends { readonly name: string; memoryScale?: MemoryScale },
>(analyzer: Analyzer, environment: Environment): Analyzer {
  const memoryScale = withoutExcluded(
    memoryScaleOf(analyzer.name, environment, OTHER_COMPILER),
    analyzer.memoryScale?.isExcluded,
  );
  return memoryScale === undefined ? analyzer : { ...analyzer, memoryScale };
}
