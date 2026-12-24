import { languageLevel, lintCompatible, lintCompiler } from '../../javac/javac-options.mts';
import { posix } from '../../javac/lint-staging.mts';
import { type LintCompiler, type LintPlan } from '../lint-plan.mts';

export const posixOf: (file: string) => string = posix;
export const languageLevelOf: (compiler: LintCompiler) => string[] = languageLevel;
export const lintCompatibleOf: (args: readonly string[]) => string[] = lintCompatible;
export const lintCompilerOf: (plan: LintPlan) => LintCompiler = lintCompiler;
