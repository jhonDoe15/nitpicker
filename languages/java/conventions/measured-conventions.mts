import { followedHelpers } from '../../../shared/conventions/evidence/followed-calls.mts';
import type { Convention } from '../../../shared/conventions/convention-types.mts';
import { withMeasures } from '../../../shared/conventions/settings.mts';
import {
  JAVA_ASSERTION_HELPERS,
  JAVA_CONVENTIONS,
  JAVA_FORMATTER,
  JAVA_FORMATTER_OPTIONS,
  JAVA_FORMATTER_VERSION,
  JAVA_INDENTATION_ID,
  JAVA_LINE_LENGTH_ID,
  JAVA_TEST_STATIC_IMPORTS,
  JAVA_WILDCARD_IMPORTS,
} from '../catalog/conventions/java-conventions.mts';
import {
  KOTLIN_ASSERTION_HELPERS,
  KOTLIN_CONVENTIONS,
  KOTLIN_INDENTATION,
  KOTLIN_LINE_LENGTH,
  KOTLIN_TRAILING_COMMAS,
  KOTLIN_WILDCARD_IMPORTS,
} from '../catalog/conventions/kotlin-conventions.mts';
import { assertionEvidence } from './measures/assertion-evidence.mts';
import {
  formatterProfile,
  indentationStep,
  javaIndentation,
  javaLineLength,
} from './measures/java-layout.mts';
import {
  testStaticImports,
  wildcardImports as javaWildcardImports,
} from './measures/java-imports.mts';
import { lineLength } from './measures/kotlin-line-length.mts';
import {
  trailingCommas,
  wildcardImports as kotlinWildcardImports,
} from './measures/kotlin-measures.mts';

export const MEASURED_JAVA_CONVENTIONS: readonly Convention[] = withMeasures(JAVA_CONVENTIONS, {
  [JAVA_FORMATTER]: { measure: formatterProfile },
  [JAVA_FORMATTER_VERSION]: { measure: (): undefined => undefined },
  [JAVA_FORMATTER_OPTIONS]: { measure: (): string[] => [] },
  [JAVA_INDENTATION_ID]: { measure: javaIndentation },
  [JAVA_LINE_LENGTH_ID]: { measure: javaLineLength },
  [JAVA_WILDCARD_IMPORTS]: { measure: javaWildcardImports },
  [JAVA_TEST_STATIC_IMPORTS]: { measure: testStaticImports },
  [JAVA_ASSERTION_HELPERS]: {
    measure: (text: string, file: string): string[] => assertionEvidence(text, file, 'java'),
    choose: followedHelpers,
  },
});

export const MEASURED_KOTLIN_CONVENTIONS: readonly Convention[] = withMeasures(KOTLIN_CONVENTIONS, {
  [KOTLIN_INDENTATION]: { measure: indentationStep },
  [KOTLIN_TRAILING_COMMAS]: { measure: trailingCommas },
  [KOTLIN_WILDCARD_IMPORTS]: { measure: kotlinWildcardImports },
  [KOTLIN_LINE_LENGTH]: { measure: lineLength },
  [KOTLIN_ASSERTION_HELPERS]: {
    measure: (text: string, file: string): string[] => assertionEvidence(text, file, 'kotlin'),
    choose: followedHelpers,
  },
});
