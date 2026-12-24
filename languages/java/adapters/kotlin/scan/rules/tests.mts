import {
  TEST_CLASS_WITHOUT_TEST_CASES,
  DETACHED_TEST_CASE,
  TEST_HELPER_IN_SOURCE,
} from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { closingIndex } from '../kotlin-source.mts';
import type { Scanned } from '../typed/scan-shapes.mts';

type Flagged = { rule: string; offset: number; subject: string };

const CLASS_MODIFIERS = 'abstract|open|sealed|private|internal|public|data|inner';
const TEST_CLASS = new RegExp(
  [
    String.raw`((?:@[\w.]+(?:\([^)]*\))?\s+)*)((?:(?:${CLASS_MODIFIERS})\s+)*)`,
    String.raw`class\s+([A-Z]\w*(?:Test|Tests|TestCase|IT))\b([^{\n]*)\{`,
  ].join(''),
  'g',
);
const TEST_ANNOTATIONS =
  'Test|ParameterizedTest|RepeatedTest|TestFactory|TestTemplate|Property|Example|Nested';
const TEST_ANNOTATION = new RegExp(String.raw`@(?:[\w.]+\.)?(?:${TEST_ANNOTATIONS})\b`);
const SUPERTYPE_CALL = /^\s*[A-Z][\w.]*\s*(?:<[^>]*>\s*)?\(/;
const SUITE = /@(?:Suite|SelectClasses|SelectPackages|RunWith|Cucumber\w*|IncludeEngines)\b/;
const FUNCTION_MODIFIERS = 'private|public|internal|protected|override|suspend|open';
const FUNCTION = new RegExp(
  String.raw`(^|\n)([ \t]*)((?:(?:${FUNCTION_MODIFIERS})\s+)*)fun\s+(\`[^\`]+\`|[A-Za-z_]\w*)\s*\(\s*\)(?:\s*:\s*Unit)?\s*\{`,
  'g',
);
const TEST_NAME = /^`.+`$|^test[A-Z_]|^should[A-Z_]/;
const TEST_PACKAGES = [
  String.raw`org\.junit`,
  String.raw`kotlin\.test`,
  String.raw`io\.kotest`,
  String.raw`io\.mockk`,
  String.raw`org\.mockito`,
  String.raw`org\.assertj`,
  String.raw`com\.google\.common\.truth`,
  'strikt',
  String.raw`org\.hamcrest`,
];
const TEST_FRAMEWORK = new RegExp(
  String.raw`^\s*import\s+(?:${TEST_PACKAGES.join('|')})\b[\w.*]*`,
  'm',
);

const TEST_MESSAGES = {
  [TEST_CLASS_WITHOUT_TEST_CASES]:
    'Add @Test functions to the class, or rename it if it is a helper (for example `TestInputGenerator` becomes `InputGenerator`): a test class without tests never runs.',
  [DETACHED_TEST_CASE]:
    'Annotate the function with @Test so JUnit runs it, or make it private if it is a helper: this test never runs.',
  [TEST_HELPER_IN_SOURCE]:
    'Move the test helper to the test sources (`src/test/kotlin`): production code must not import a test framework.',
};

function hasSuperclassCall(header: string): boolean {
  const colon = header.indexOf(':');
  return (
    colon !== -1 &&
    header
      .slice(colon + 1)
      .split(',')
      .some((part) => SUPERTYPE_CALL.test(part))
  );
}

function annotatedBefore(body: string, index: number): boolean {
  const before = body.slice(0, index).trimEnd();
  return /@[\w.]+(?:\([^)]*\))?$/.test(before);
}

function detached(scanned: Scanned, open: number, close: number): Flagged[] {
  const body = scanned.code.slice(open, close);
  return [...body.matchAll(FUNCTION)].flatMap((match) => {
    const [, lead = '', indent = '', modifiers = '', name = ''] = match;
    const index = match.index + lead.length + indent.length;
    if (/\b(?:private|override)\b/.test(modifiers) || !TEST_NAME.test(name)) {
      return [];
    }
    if (annotatedBefore(body, index)) {
      return [];
    }
    const from = open + match.index + match[0].indexOf(name, lead.length + indent.length);
    const subject = scanned.source.slice(from, from + name.length);
    return [{ rule: DETACHED_TEST_CASE, offset: open + index, subject }];
  });
}

export function testClassesWithoutTests(scanned: Scanned): Flagged[] {
  return [...scanned.code.matchAll(TEST_CLASS)].flatMap((match) => {
    const [, annotations = '', modifiers = '', name = '', header = ''] = match;
    const open = match.index + match[0].length - 1;
    const close = closingIndex(scanned.code, open);
    const body = scanned.code.slice(open, close);
    if (
      /\b(?:abstract|open|sealed)\b/.test(modifiers) ||
      hasSuperclassCall(header) ||
      SUITE.test(annotations) ||
      TEST_ANNOTATION.test(annotations)
    ) {
      return [];
    }
    if (!TEST_ANNOTATION.test(body)) {
      return [{ rule: TEST_CLASS_WITHOUT_TEST_CASES, offset: match.index, subject: name }];
    }
    return detached(scanned, open, close);
  });
}

export function testHelpersInSource(scanned: Scanned): Flagged[] {
  const imported = TEST_FRAMEWORK.exec(scanned.code);
  return imported === null
    ? []
    : [
        {
          rule: TEST_HELPER_IN_SOURCE,
          offset: imported.index + imported[0].search(/\S/),
          subject: imported[0].trim(),
        },
      ];
}

export const kotlinSourceRules = {
  messages: TEST_MESSAGES,
  main: [testHelpersInSource],
  test: [testClassesWithoutTests],
};
