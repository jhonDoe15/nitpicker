import { isPlainObject } from '../../../../../../shared/values/readers.mts';
import { runPsiProgram as untypedRunPsiProgram } from '../../../test-support/kotlin/kotlin-psi-program.mts';

type Named = {
  readonly id: string;
  readonly name: string;
  readonly [field: string]: unknown;
};

export type PsiCompiler = {
  readonly javaHome: string | undefined;
  readonly classpath: string;
  readonly classes: string;
  readonly pinned: string | undefined;
  readonly published?: true;
};

export type PsiRun = {
  readonly status: unknown;
  readonly log: string;
  readonly metrics: { readonly functions: readonly Named[]; readonly [field: string]: unknown };
  readonly facts: {
    readonly design: {
      readonly types: readonly Named[];
      readonly callables: readonly Named[];
      readonly modules: readonly unknown[];
      readonly [field: string]: unknown;
    };
    readonly [field: string]: unknown;
  };
};
function isMetrics(value: unknown): value is PsiRun['metrics'] {
  return isPlainObject(value) && Array.isArray(value['functions']);
}

function isFacts(value: unknown): value is PsiRun['facts'] {
  return isPlainObject(value) && isPlainObject(value['design']);
}

export function runPsiProgram(
  compiler: PsiCompiler,
  project: string,
  roots?: readonly string[],
  properties?: readonly string[],
): PsiRun {
  const run = untypedRunPsiProgram(compiler, project, roots, properties);
  return {
    status: run.status,
    log: run.log,
    metrics: isMetrics(run.metrics) ? run.metrics : { functions: [] },
    facts: isFacts(run.facts) ? run.facts : { design: { types: [], callables: [], modules: [] } },
  };
}
