import type { EngineRule } from '../typed/rule-facts.mts';

const EFFECT_RULE: EngineRule = { asks: true };

export const IDIOM_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['effect-no-manual-error-tag', EFFECT_RULE],
  ['effect-no-manual-tag-comparison', EFFECT_RULE],
  ['effect-no-manual-tagged-construction', EFFECT_RULE],
  ['effect-no-service-constructor-imports', EFFECT_RULE],
  ['effect-prefer-match', EFFECT_RULE],
  ['no-known-value-widening', { needs: 'types' }],
  ['require-readable-spacing', {}],
];
