import { MISUSED_PATTERNS, MISUSED_PLACED } from '../misused/spotbugs-misused-placed.mts';
import type { Placed } from '../typed/placement.mts';

const PERMISSION = 'OVERLY_PERMISSIVE_FILE_PERMISSION';
const WARNED = { 2: 'warning' } as const;
const PASSWORD = 'HARD_CODE_PASSWORD';

export const JUDGED_PATTERNS: readonly string[] = [
  ...MISUSED_PATTERNS,
  'DESERIALIZATION_GADGET',
  'ENTITY_LEAK',
  'ENTITY_MASS_ASSIGNMENT',
  'FILE_UPLOAD_FILENAME',
  'MODIFICATION_AFTER_VALIDATION',
  PERMISSION,
  'SPRING_UNVALIDATED_REDIRECT',
  'TEMPLATE_INJECTION_FREEMARKER',
  'TEMPLATE_INJECTION_VELOCITY',
  'WEAK_FILENAMEUTILS',
];

export const HANDLED_PLACED: Readonly<Record<string, Placed>> = {
  ...MISUSED_PLACED,
  DESERIALIZATION_GADGET: {
    text: 'This class could be used as deserialization gadget',
    levels: { 2: 'warning', 3: 'note' },
  },
  ENTITY_LEAK: { text: 'Unexpected property leak', levels: WARNED },
  ENTITY_MASS_ASSIGNMENT: { text: 'Mass assignment', levels: WARNED },
  FILE_UPLOAD_FILENAME: { text: 'Tainted filename read', levels: WARNED },
  MODIFICATION_AFTER_VALIDATION: {
    text: 'String is modified after validation and not before it',
    levels: { 3: 'note' },
  },
  [PERMISSION]: { text: 'Overly permissive file permission', levels: WARNED },
  SPRING_UNVALIDATED_REDIRECT: { text: 'Spring Unvalidated Redirect', levels: WARNED },
  TEMPLATE_INJECTION_FREEMARKER: {
    text: 'Potential template injection with Freemarker',
    levels: WARNED,
  },
  TEMPLATE_INJECTION_VELOCITY: {
    text: 'Potential template injection with Velocity',
    levels: WARNED,
  },
  WEAK_FILENAMEUTILS: { text: 'FilenameUtils not filtering null bytes', levels: { 3: 'note' } },
};

export const HANDLED_DETECTORS: Readonly<Record<string, readonly string[]>> = {
  ImproperHandlingUnicodeDetector: ['IMPROPER_UNICODE'],
  ErrorMessageExposureDetector: ['INFORMATION_EXPOSURE_THROUGH_AN_ERROR_MESSAGE'],
  AnonymousLdapDetector: ['LDAP_ANONYMOUS'],
  UnsafeJacksonDeserializationDetector: ['JACKSON_UNSAFE_DESERIALIZATION'],
  WeakFilenameUtilsMethodDetector: ['WEAK_FILENAMEUTILS'],
  FileUploadFilenameDetector: ['FILE_UPLOAD_FILENAME'],
  DeserializationGadgetDetector: ['DESERIALIZATION_GADGET'],
  ModificationAfterValidationDetector: ['MODIFICATION_AFTER_VALIDATION'],
  VelocityDetector: ['TEMPLATE_INJECTION_VELOCITY'],
  FreemarkerDetector: ['TEMPLATE_INJECTION_FREEMARKER'],
  SpringUnvalidatedRedirectDetector: ['SPRING_UNVALIDATED_REDIRECT'],
  SpringEntityLeakDetector: ['ENTITY_LEAK', 'ENTITY_MASS_ASSIGNMENT'],
  OverlyPermissiveFilePermissionDetector: [PERMISSION],
  SuspiciousCommandDetector: [PERMISSION],
  RedosAnnotationDetector: ['REDOS'],
  SpelViewDetector: ['SPEL_INJECTION'],
  SslDisablerDetector: ['WEAK_TRUST_MANAGER', 'WEAK_HOSTNAME_VERIFIER'],
  XssMvcApiDetector: ['SCALA_XSS_MVC_API'],
  GoogleApiKeyDetector: [PASSWORD],
  KotlinHardcodedPasswordEqualsDetector: [PASSWORD],
  KotlinHardcodePasswordInMapDetector: [PASSWORD],
};
