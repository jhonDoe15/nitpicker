import { parseRunnerArguments } from '../../../../core/tooling/runner-arguments.mts';
import type {
  ConfigureOptions,
  RunnerConfig,
} from '../../../../core/tooling/runner-language/configure/configure-types.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { declaredToolDigest } from '../tool-config/declared/declared-choices.mts';
import { callUntyped, javaPolicyOf, type JavaPolicy } from './java-values.mts';

export type JavaRunnerConfig = RunnerConfig & {
  readonly kotlin?: { readonly formatter?: string; readonly detektConfig?: string } | undefined;
  readonly java?:
    | {
        readonly buildTool?: string;
        readonly analyzeGeneratedSources: boolean;
        readonly neverReturns?: readonly string[];
      }
    | undefined;
};

export type JavaConfigureOptions = ConfigureOptions & JavaRunnerConfig;

export type JavaConfig = {
  readonly preset?: string | undefined;
  readonly exceptions?: unknown;
  readonly thresholds?: Readonly<Record<string, unknown>> | undefined;
  readonly [key: string]: unknown;
};

export type ParsedArguments = {
  readonly policy: JavaPolicy;
  readonly [field: string]: unknown;
};

export function parseArguments(
  argumentList: readonly string[],
  spec: {
    runner: string;
    choices: Record<string, readonly string[]>;
    precedenceTools: string[];
  },
): ParsedArguments {
  const parsed = callUntyped(parseRunnerArguments, argumentList, spec);
  return { ...fieldsOf(parsed), policy: javaPolicyOf(fieldOf(parsed, 'policy')) };
}
export const toolDigest: (
  declared: Record<string, readonly string[] | undefined>,
  policyRoot: string,
) => string = declaredToolDigest;
