import { createRequire } from 'node:module';
import path from 'node:path';
import { fieldOf } from '../../../../shared/values/readers.mts';
import type { LintMessage } from '../suggestions/typed/suggestion-views.mts';

type Fixed = { readonly fixed: boolean; readonly output: string };
type ApplyFixes = (text: string, messages: readonly LintMessage[], shouldFix: boolean) => Fixed;

export type FixLoop = {
  passes: number;
  previous: string | undefined;
  secondPrevious: string | undefined;
  fixing: boolean;
};

export type LoopStep = {
  readonly output: string | undefined;
  readonly messages: readonly LintMessage[];
  readonly again: boolean;
};

const MAX_AUTOFIX_PASSES = 10;

export const LOOP_PASSES = MAX_AUTOFIX_PASSES + 1;

const require = createRequire(import.meta.url);

function eslintFixer(): ApplyFixes {
  const root = path.dirname(require.resolve('eslint/package.json'));
  const loaded: unknown = require(path.join(root, 'lib', 'linter', 'source-code-fixer.js'));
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

const applyFixes = eslintFixer();

export function newFixLoop(): FixLoop {
  return { passes: 0, previous: undefined, secondPrevious: undefined, fixing: true };
}

export function loopStep(
  loop: FixLoop,
  text: string,
  { messages, fatal }: { readonly messages: readonly LintMessage[]; readonly fatal: boolean },
): LoopStep {
  const settled = { output: undefined, messages, again: false };
  if (fatal || !loop.fixing) {
    return settled;
  }
  const { fixed, output } = applyFixes(text, messages, true);
  if (!fixed) {
    return settled;
  }
  loop.passes += 1;
  loop.secondPrevious = loop.previous;
  loop.previous = text;
  const circular = loop.passes > 1 && output === loop.secondPrevious;
  loop.fixing = !circular && loop.passes < MAX_AUTOFIX_PASSES;
  return { output, messages: [], again: true };
}
