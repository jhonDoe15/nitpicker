import {
  CONSTANT_LOOKUP_IN_LOOP,
  REPEATED_CALL,
} from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { constantLookups } from './constant-lookups.mts';
import { repeatedCalls } from './repeated-calls.mts';

const REPEATED_WORK_MESSAGES = {
  [CONSTANT_LOOKUP_IN_LOOP]:
    'This reflective lookup finds the same class, method, field or constructor on every pass of this loop or callback: its arguments are constants and nothing in the loop changes what it finds. Look it up once before the loop (or in a companion object `val`) and reuse the result.',
  [REPEATED_CALL]:
    'This call runs again with the same arguments: once to test the result and once more to use it, with nothing in between that could change the answer. Keep the first result in a local and use that (`val found = resolve(key); if (found != null) ...`).',
};

export const kotlinSourceRules = {
  messages: REPEATED_WORK_MESSAGES,
  main: [constantLookups, repeatedCalls],
};
