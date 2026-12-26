import { REVIEW, SAFE } from '../../../../core/fix/engine/safety.mts';
import type { PresetRule } from '../../../../core/fix/typed/fix-types.mts';
import { RUFF_PROMOTED_FIXES } from './python-rule-ids.mts';
import { REVIEW_CODES } from './review-rules.mts';

const PRESETS = ['python'];

export const selectedFixers: readonly PresetRule[] = [
  ...RUFF_PROMOTED_FIXES.map((rule) => ({ tool: 'ruff', rule, safety: SAFE, presets: PRESETS })),
  ...REVIEW_CODES.map((rule) => ({ tool: 'ruff', rule, safety: REVIEW, presets: PRESETS })),
];
