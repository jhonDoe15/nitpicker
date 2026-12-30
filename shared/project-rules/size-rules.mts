import LIMITS from '../limits/limits.json' with { type: 'json' };
import type { LanguageColumns, RuleEntry, SizeColumns } from './typed/rule-types.mts';

const STRUCTURE_TOOL = 'structure';

const { sizes, wordings } = LIMITS;

export const FILE_RULE_IDS = {
  fileLines: sizes.fileLines.rule,
  lineLength: sizes.lineLength.rule,
  folderFiles: sizes.folderFiles.rule,
};

export const SIZE_RULE_IDS = {
  folderDepth: sizes.folderDepth.rule,
  classMethods: sizes.classMethods.rule,
  classFields: sizes.classFields.rule,
  inheritanceDepth: sizes.inheritanceDepth.rule,
};

export const FILE_LIMIT_DEFAULTS = {
  fileLines: sizes.fileLines.limit,
  testFileLines: sizes.fileLines.testLimit,
  lineLength: sizes.lineLength.limit,
  folderFiles: sizes.folderFiles.limit,
};

export const CLASS_LIMIT_DEFAULTS = {
  classMethods: sizes.classMethods.limit,
  classFields: sizes.classFields.limit,
  inheritanceDepth: sizes.inheritanceDepth.limit,
};

export const FOLDER_DEPTH_DEFAULTS = sizes.folderDepth.limits;

export const JAVA_SIZE_RULES: string[] = Object.values(SIZE_RULE_IDS);

export const TYPESCRIPT_SIZE_RULES: string[] = [SIZE_RULE_IDS.folderDepth];

export const PYTHON_SIZE_RULES: string[] = Object.values(SIZE_RULE_IDS);

export const GO_SIZE_RULES: string[] = [
  SIZE_RULE_IDS.folderDepth,
  SIZE_RULE_IDS.classMethods,
  SIZE_RULE_IDS.classFields,
];

export const JAVA_LINE_LENGTH = 100;

type SizeTextName =
  | 'fileLines'
  | 'lineLength'
  | 'folderFiles'
  | 'folderDepth'
  | 'classMethods'
  | 'classFields'
  | 'recordComponents'
  | 'typeMethods'
  | 'structFields'
  | 'inheritanceDepth';

/** The texts of the size limits by what they say: `found` over the limit, `grew` since the base, or `held` at it. */
export function sizeTexts(said: 'found' | 'grew' | 'held', end = ''): Record<SizeTextName, string> {
  return {
    fileLines: sizes.fileLines[said] + end,
    lineLength: sizes.lineLength[said] + end,
    folderFiles: sizes.folderFiles[said] + end,
    folderDepth: sizes.folderDepth[said] + end,
    classMethods: sizes.classMethods[said] + end,
    classFields: sizes.classFields[said] + end,
    recordComponents: wordings.recordComponents[said] + end,
    typeMethods: wordings.typeMethods[said] + end,
    structFields: wordings.structFields[said] + end,
    inheritanceDepth: sizes.inheritanceDepth[said] + end,
  };
}

function fileRules(enforcedBy: LanguageColumns): RuleEntry[] {
  return [
    {
      id: FILE_RULE_IDS.fileLines,
      check: STRUCTURE_TOOL,
      limit: `more than ${String(FILE_LIMIT_DEFAULTS.fileLines)} lines in a source file or ${String(FILE_LIMIT_DEFAULTS.testFileLines)} in a test file; pure Java \`@Override\` forwarders are not counted; override with \`thresholds.fileLines\` and \`thresholds.testFileLines\``,
      enforcedBy,
    },
    {
      id: FILE_RULE_IDS.lineLength,
      check: STRUCTURE_TOOL,
      limit: `a line longer than ${String(FILE_LIMIT_DEFAULTS.lineLength)} characters, except imports, URLs, string literal text, the leading comment block, lint directive comments and generated files; override with \`thresholds.lineLength\` (Java files: the width of the formatter, ${String(JAVA_LINE_LENGTH)} for google-java-format and 120 for palantir-java-format, or the \`java.lineLength\` convention (a Checkstyle \`LineLength\` max, a pin, or measured when no formatter runs); Kotlin files: detekt's)`,
      enforcedBy,
    },
    {
      id: FILE_RULE_IDS.folderFiles,
      check: STRUCTURE_TOOL,
      limit: `more than ${String(FILE_LIMIT_DEFAULTS.folderFiles)} source files, or test files, directly in one folder; override with \`thresholds.folderFiles\``,
      enforcedBy,
    },
  ];
}

const TYPESCRIPT_DEPTH = `code more than ${String(FOLDER_DEPTH_DEFAULTS.typescript)} folder below \`features/<feature>/<layer>/\` (TypeScript)`;
const JAVA_DEPTH = `more than ${String(FOLDER_DEPTH_DEFAULTS.java)} packages below the root package (Java, Kotlin)`;
const PYTHON_DEPTH = `more than ${String(FOLDER_DEPTH_DEFAULTS.python)} packages below the root package (Python)`;
const GO_DEPTH = `more than ${String(FOLDER_DEPTH_DEFAULTS.go)} packages below the module root, \`internal\` not counted (Go)`;

const GO_NO_INHERITANCE =
  'the language has no inheritance: a struct embeds other types as fields and their methods are promoted, so there is no chain of superclasses to measure';

function classRule(id: string, limit: string, enforcedBy: LanguageColumns): RuleEntry {
  return { id, check: STRUCTURE_TOOL, limit, enforcedBy };
}

export function sizeRules({ all, withKotlin, withGo }: SizeColumns): RuleEntry[] {
  const classes = withKotlin(all, true);
  return [
    ...fileRules({ ...withGo(withKotlin(all, true)), rust: true }),
    {
      id: SIZE_RULE_IDS.folderDepth,
      check: STRUCTURE_TOOL,
      limit: `${TYPESCRIPT_DEPTH}, ${JAVA_DEPTH}, ${PYTHON_DEPTH} or ${GO_DEPTH}; override with \`thresholds.folderDepth\``,
      enforcedBy: withGo(withKotlin(all, true)),
    },
    classRule(
      SIZE_RULE_IDS.classMethods,
      `more than ${String(CLASS_LIMIT_DEFAULTS.classMethods)} methods in a class (Java: a pure \`@Override\` forwarder is not counted; TypeScript: nor is a method that only calls the same method, with the same parameters, of a field typed as an interface the class \`implements\`) of the main Java sources, the Python source roots or the TypeScript and JavaScript sources, or on a Go type outside test files; override with \`thresholds.classMethods\``,
      withGo(classes),
    ),
    classRule(
      SIZE_RULE_IDS.classFields,
      `more than ${String(CLASS_LIMIT_DEFAULTS.classFields)} instance fields in a class of the main Java sources, the Python source roots or the TypeScript and JavaScript sources, or in a Go struct outside test files; override with \`thresholds.classFields\``,
      withGo(classes),
    ),
    {
      ...classRule(
        SIZE_RULE_IDS.inheritanceDepth,
        `a class more than ${String(CLASS_LIMIT_DEFAULTS.inheritanceDepth)} superclasses deep in the main Java sources, the Python source roots or the TypeScript and JavaScript sources (Go has no inheritance); override with \`thresholds.inheritanceDepth\``,
        classes,
      ),
      notApplicable: { go: GO_NO_INHERITANCE },
    },
  ];
}
