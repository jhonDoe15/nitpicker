import type { Environment } from '../../../../../shared/processes/environment.mts';
import { sharedTypedServer } from '../../../../../shared/engine/typed-server/typed-server.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { CODING_STANDARDS, ESLINT_LINT, TYPESCRIPT_TYPECHECK } from '../../checks/constants.mts';
import { typecheckServed } from '../../modules/program-reach/served-typecheck.mts';

type Carried = {
  readonly name: string;
  carriedBy?: string | undefined;
  carriedIn?: (projectRoot: string) => boolean;
  runsAloneWhenUnanswered?: boolean;
};

/**
 * Lets the lint check the types on the compilers that it opens for its rules. With a compiler server that the packages
 * of one run share, the type check asks that one instead.
 */
export function withTypecheckCarrier<Analyzer extends Carried>(
  analyzer: Analyzer,
  environment: Environment,
): Analyzer {
  return analyzer.name === TYPESCRIPT_TYPECHECK && sharedTypedServer(environment) === undefined
    ? { ...analyzer, carriedBy: ESLINT_LINT, carriedIn: typecheckServed }
    : analyzer;
}

/** Runs the type check on its own, for a lint or a type check that does not compile in the engine. */
export function withoutTypecheckCarrier<Analyzer extends Carried>(analyzer: Analyzer): Analyzer {
  return analyzer.name === TYPESCRIPT_TYPECHECK ? { ...analyzer, carriedBy: undefined } : analyzer;
}

/**
 * Lets the lint answer the coding-standards check, which has the engine read the same files. Its own report stays the
 * same: only the engine call is shared.
 */
export function withStandardsCarrier<Analyzer extends Carried>(analyzer: Analyzer): Analyzer {
  return analyzer.name === CODING_STANDARDS
    ? { ...analyzer, carriedBy: ESLINT_LINT, runsAloneWhenUnanswered: true }
    : analyzer;
}

const ENGINE_CHECKS = new Set([CODING_STANDARDS, TYPESCRIPT_TYPECHECK]);

/** Runs the checks on their own that a lint can only answer with nitpicker's engine. */
export function withoutEngineCarrier<Analyzer extends Carried>(analyzer: Analyzer): Analyzer {
  return ENGINE_CHECKS.has(analyzer.name) ? { ...analyzer, carriedBy: undefined } : analyzer;
}

/** Whether the config picks an engine for the lint that asks nitpicker's engine nothing about types. */
export function lintsWithoutEngine(settings: unknown): boolean {
  return fieldOf(settings, 'engine') === 'eslint';
}
