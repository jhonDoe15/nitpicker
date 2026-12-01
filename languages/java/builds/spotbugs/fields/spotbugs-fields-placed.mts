import type { Placed } from '../placed/spotbugs-placed-type.mts';

const NOTE = 'note';

export const MUTABLE_STATIC_PATTERNS: readonly string[] = [
  'MS_SHOULD_BE_FINAL',
  'MS_PKGPROTECT',
  'MS_FINAL_PKGPROTECT',
  'MS_SHOULD_BE_REFACTORED_TO_BE_FINAL',
  'MS_MUTABLE_HASHTABLE',
  'MS_OOI_PKGPROTECT',
  'MS_MUTABLE_ARRAY',
  'MS_CANNOT_BE_FINAL',
  'MS_MUTABLE_COLLECTION',
  'MS_MUTABLE_COLLECTION_PKGPROTECT',
];

export const FIELD_PLACED: Readonly<Record<string, Placed>> = {
  MS_SHOULD_BE_FINAL: {
    text: "Field isn't final but should be",
    levels: { 1: NOTE, 2: NOTE },
  },
  MS_PKGPROTECT: {
    text: 'Field should be package protected',
    levels: { 2: NOTE },
  },
  MS_FINAL_PKGPROTECT: {
    text: 'Field should be both final and package protected',
    levels: { 2: NOTE },
  },
  MS_SHOULD_BE_REFACTORED_TO_BE_FINAL: {
    text: "Field isn't final but should be refactored to be so",
    levels: { 1: NOTE, 2: NOTE },
  },
  MS_MUTABLE_HASHTABLE: {
    text: 'Field is a mutable Hashtable',
    levels: { 1: NOTE, 2: NOTE },
  },
  MS_OOI_PKGPROTECT: {
    text: 'Field should be moved out of an interface and made package protected',
    levels: { 2: NOTE },
  },
  MS_MUTABLE_ARRAY: {
    text: 'Field is a mutable array',
    levels: { 1: NOTE, 2: NOTE },
  },
  MS_CANNOT_BE_FINAL: {
    text: "Field isn't final and cannot be protected from malicious code",
    levels: { 2: NOTE },
  },
  MS_MUTABLE_COLLECTION: {
    text: 'Field is a mutable collection',
    levels: { 1: NOTE },
  },
  MS_MUTABLE_COLLECTION_PKGPROTECT: {
    text: 'Field is a mutable collection which should be package protected',
    levels: { 2: NOTE },
  },
  URF_UNREAD_FIELD: { text: 'Unread field', levels: { 2: NOTE } },
  URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD: {
    text: 'Unread public/protected field',
    levels: { 2: NOTE },
  },
  UUF_UNUSED_FIELD: { text: 'Unused field', levels: { 2: NOTE } },
  UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD: {
    text: 'Unused public or protected field',
    levels: { 2: NOTE },
  },
  UWF_UNWRITTEN_FIELD: { text: 'Unwritten field', levels: { 2: NOTE } },
};
