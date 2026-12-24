import { fieldOf } from '../../../../shared/values/readers.mts';
import { codeExtensionNames } from '../layout.mts';
import { typecheckProgramRoots } from '../modules/program-reach/program-roots.mts';
import { holdsProgram, programReachRoots } from '../modules/program-reach/workspace-reach.mts';
import { type Compilers, type Sizing, sizingOf } from './compiler/program-sizes.mts';
import { compiledInRunner, typecheckServed } from '../modules/program-reach/served-typecheck.mts';
import { sharedTypedServer } from '../../../../shared/engine/typed-server/typed-server.mts';

type ProgramRoots = (projectRoot: string) => readonly string[];
const TYPECHECK = 'typescript-typecheck';
const OTHER_COMPILER: Compilers = 'other';
const PROGRAM_ROOTS = new Map<string, ProgramRoots>([[TYPECHECK, typecheckProgramRoots]]);

type Served = {
  readonly served: (projectRoot: string) => boolean;
  readonly keptMegabytes?: number;
};

const HANDED_BACK_DESIGN_MEGABYTES = 1000;
const SERVED_PROGRAM_CHECKS = new Map<string, Served>([
  ['structure', { served: () => false, keptMegabytes: HANDED_BACK_DESIGN_MEGABYTES }],
  [TYPECHECK, { served: typecheckServed }],
]);

const COMPILED_IN_RUNNER = new Set(['structure', TYPECHECK]);

type MemoryScale = {
  perThousandFilesMegabytes: number;
  baseMegabytes?: number;
  extensions: readonly string[];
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
>(analyzer: Analyzer, environment: Environment): Analyzer {
  const timeoutScale = withProgramRoots(analyzer.name, analyzer.timeoutScale);
  const memoryScale = memoryScaleOf(analyzer.name, environment);
  return {
    ...analyzer,
    ...(timeoutScale === undefined ? {} : { timeoutScale }),
    ...(memoryScale === undefined ? {} : { memoryScale }),
  };
}

type Environment = Readonly<Record<string, string | undefined>>;

function programNeed(
  served: Served | undefined,
  environment: Environment,
  megabytes: number,
): Pick<MemoryScale, 'programMegabytes' | 'holdsProgram'> {
  const server = sharedTypedServer(environment) === undefined ? undefined : served;
  return {
    programMegabytes: Math.min(server?.keptMegabytes ?? megabytes, megabytes),
    holdsProgram: (projectRoot) =>
      holdsProgram(projectRoot) && !(server?.served(projectRoot) ?? false),
  };
}

function programScale(
  analyzerName: string,
  sizing: Sizing,
  environment: Environment,
): Partial<MemoryScale> {
  return sizing.program === undefined
    ? {}
    : {
        roots: programReachRoots,
        ...(sizing.programInChildren === undefined ? {} : { programInChildren: true }),
        ...programNeed(SERVED_PROGRAM_CHECKS.get(analyzerName), environment, sizing.program),
      };
}

function sizedByProject(
  analyzerName: string,
  environment: Environment,
  scale: MemoryScale,
): MemoryScale {
  return COMPILED_IN_RUNNER.has(analyzerName)
    ? {
        ...scale,
        inProject: (projectRoot) =>
          compiledInRunner(projectRoot)
            ? memoryScaleOf(analyzerName, environment, OTHER_COMPILER)
            : scale,
      }
    : scale;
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
  const scale = {
    perThousandFilesMegabytes: sizing.perThousandFiles,
    baseMegabytes: sizing.base,
    extensions: codeExtensionNames,
    ...programScale(analyzerName, sizing, environment),
  };
  return compilers === OTHER_COMPILER ? scale : sizedByProject(analyzerName, environment, scale);
}

function typechecksOwnProgram(settings: unknown): boolean {
  return fieldOf(settings, 'engine') === 'project' || fieldOf(settings, 'project') !== undefined;
}

export function withOwnTypecheckProgram<
  Analyzer extends { readonly name: string; memoryScale?: MemoryScale },
>(analyzer: Analyzer, settings: unknown): Analyzer {
  return analyzer.name === TYPECHECK && typechecksOwnProgram(settings)
    ? withOtherCompilerSizes(analyzer, {})
    : analyzer;
}

/** Sizes an analyzer for a compiler other than tsrs, which needs several times the memory for one program. */
export function withOtherCompilerSizes<
  Analyzer extends { readonly name: string; memoryScale?: MemoryScale },
>(analyzer: Analyzer, environment: Environment): Analyzer {
  const memoryScale = memoryScaleOf(analyzer.name, environment, OTHER_COMPILER);
  return memoryScale === undefined ? analyzer : { ...analyzer, memoryScale };
}
