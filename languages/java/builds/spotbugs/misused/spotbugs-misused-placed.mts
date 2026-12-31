import type { Placed } from '../typed/placement.mts';

export const MISUSED_PATTERNS: readonly string[] = [
  'IMPROPER_UNICODE',
  'INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE',
];

export const MISUSED_PLACED: Readonly<Record<string, Placed>> = {
  IMPROPER_UNICODE: {
    text: 'Improper handling of Unicode transformations',
    levels: { 3: 'note' },
  },
  INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE: {
    text: 'Information Exposure Through An Error Message',
    levels: { 2: 'warning' },
  },
};
