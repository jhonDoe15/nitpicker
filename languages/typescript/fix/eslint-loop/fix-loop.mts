import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf } from '../../../../shared/values/readers.mts';
import type { Reported } from '../selection/write-planned.mts';
import type { LintMessage } from '../suggestions/typed/suggestion-views.mts';

type Fixed = { readonly fixed: boolean; readonly output: string };
type ApplyFixes = (text: string, messages: readonly LintMessage[], shouldFix: boolean) => Fixed;

export type FixLoop = {
  readonly passes: number;
  readonly previous: string | undefined;
  readonly fixing: boolean;
};

export type LoopStep = {
  readonly loop: FixLoop;
  readonly output: string | undefined;
  readonly messages: readonly LintMessage[];
  readonly again: boolean;
};

const MAX_AUTOFIX_PASSES = 10;

export const LOOP_PASSES = MAX_AUTOFIX_PASSES + 1;

const require = createRequire(import.meta.url);

export function fixerFrom(loaded: unknown): ApplyFixes {
  const applyFixes: unknown =
    typeof loaded === 'function' ? Reflect.get(loaded, 'applyFixes') : undefined;
  if (typeof applyFixes !== 'function') {
    throw new TypeError('ESLint no longer ships its source code fixer');
  }
  return (text, messages, shouldFix) => {
    const fixed: unknown = Reflect.apply(applyFixes, undefined, [text, messages, shouldFix]);
    return { fixed: fieldOf(fixed, 'fixed') === true, output: String(fieldOf(fixed, 'output')) };
  };
}

function eslintFixer(): ApplyFixes {
  const root = path.dirname(require.resolve('eslint/package.json'));
  return fixerFrom(require(path.join(root, 'lib', 'linter', 'source-code-fixer.js')));
}

function applyFixes(...args: Parameters<ApplyFixes>): Fixed {
  return eslintFixer()(...args);
}

export function newFixLoop(): FixLoop {
  return { passes: 0, previous: undefined, fixing: true };
}

export function loopStep(
  loop: FixLoop,
  text: string,
  { messages, fatal }: { readonly messages: readonly LintMessage[]; readonly fatal: boolean },
): LoopStep {
  const settled = { loop, output: undefined, messages, again: false };
  if (fatal || !loop.fixing) {
    return settled;
  }
  const { fixed, output } = applyFixes(text, messages, true);
  if (!fixed) {
    return settled;
  }
  const passes = loop.passes + 1;
  const circular = passes > 1 && output === loop.previous;
  const next = {
    passes,
    previous: text,
    fixing: !circular && passes < MAX_AUTOFIX_PASSES,
  };
  return { loop: next, output, messages: [], again: true };
}

export type LoopedFile = { readonly reported: Reported; readonly step: LoopStep };

export function loopedFile(
  loop: FixLoop | undefined,
  before: Buffer | undefined,
  file: Reported,
): LoopedFile {
  const step = loopStep(loop ?? newFixLoop(), before?.toString('utf8') ?? '', file);
  return { reported: { ...file, output: step.output, messages: step.messages }, step };
}
