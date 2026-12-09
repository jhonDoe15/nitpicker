import type { EngineRule, FactProject } from '../typed/rule-facts.mts';
import { fileLibraries } from '../library-facts/project-libraries-fact.mts';

const EFFECT = 'effect';

function effectFacts(
  filename: string,
  _options: readonly unknown[],
  project: FactProject,
): Record<string, string> {
  return { effect: String(fileLibraries(filename, project)?.validation.includes(EFFECT) === true) };
}

const EFFECT_RULE: EngineRule = { facts: effectFacts };

export const IDIOM_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['effect-no-manual-error-tag', EFFECT_RULE],
  ['effect-no-manual-tag-comparison', EFFECT_RULE],
  ['effect-no-manual-tagged-construction', EFFECT_RULE],
  ['effect-no-service-constructor-imports', EFFECT_RULE],
  ['effect-prefer-match', EFFECT_RULE],
  ['no-known-value-widening', { needs: 'types' }],
  ['require-readable-spacing', {}],
];
