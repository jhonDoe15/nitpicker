import { OVERRIDE_DROPS_BASE_STATE } from '../../../catalog/rules/effects-rule-names.mts';
import { code } from './text.mts';
import type { BaseStateFact } from './message-facts.mts';

function baseState({ method, field, reader }: BaseStateFact): string {
  return [
    `Keep ${code(field)} of the base class correct: call the \`super\` method too, or override ${code(`${reader}()`)}`,
    `so it answers from where this override puts the work. ${code(`${method}()`)} moves the work of the method it`,
    `overrides elsewhere, so ${code(field)} misses its update, and the inherited ${code(`${reader}()`)} still reads it.`,
  ].join(' ');
}

export const INHERITANCE_MESSAGES = {
  [OVERRIDE_DROPS_BASE_STATE]: baseState,
};
