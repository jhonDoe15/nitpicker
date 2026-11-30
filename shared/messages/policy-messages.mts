import {
  SIZE_HELD_MESSAGES,
  sizeGrewMessages,
  sizeMessages,
} from '../project-rules/size-rules.mts';
import { sourceRuleMessages } from '../project-rules/source-rules.mts';
import {
  BASE_GREW_MESSAGES,
  BASE_HELD_MESSAGES,
  BASE_MESSAGES,
  EXCEPTION_HINT,
  allowedForm,
} from './messages.mts';

export const MESSAGES = {
  ...BASE_MESSAGES,
  ...sizeMessages(EXCEPTION_HINT, allowedForm),
  ...sourceRuleMessages(EXCEPTION_HINT, allowedForm),
};

export const GREW_MESSAGES = {
  ...BASE_GREW_MESSAGES,
  ...sizeGrewMessages(EXCEPTION_HINT, allowedForm),
};

export const HELD_MESSAGES = { ...BASE_HELD_MESSAGES, ...SIZE_HELD_MESSAGES };
