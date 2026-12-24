import type { Allowed, LanguageColumns, RuleEntry, SizeColumns } from './typed/rule-types.mts';

const STRUCTURE_TOOL = 'structure';

export const FILE_RULE_IDS = {
  fileLines: 'file-lines-limit',
  lineLength: 'line-length-limit',
  folderFiles: 'folder-files-limit',
};

export const SIZE_RULE_IDS = {
  folderDepth: 'folder-depth-limit',
  classMethods: 'class-methods-limit',
  classFields: 'class-fields-limit',
  inheritanceDepth: 'inheritance-depth-limit',
};

export const FILE_LIMIT_DEFAULTS = {
  fileLines: 300,
  testFileLines: 500,
  lineLength: 120,
  folderFiles: 6,
};

export const CLASS_LIMIT_DEFAULTS = {
  classMethods: 20,
  classFields: 10,
  inheritanceDepth: 3,
};

export const FOLDER_DEPTH_DEFAULTS = { typescript: 1, java: 4, python: 4, go: 4 };

export const JAVA_SIZE_RULES: string[] = Object.values(SIZE_RULE_IDS);

export const TYPESCRIPT_SIZE_RULES: string[] = [SIZE_RULE_IDS.folderDepth];

export const PYTHON_SIZE_RULES: string[] = Object.values(SIZE_RULE_IDS);

export const GO_SIZE_RULES: string[] = [
  SIZE_RULE_IDS.folderDepth,
  SIZE_RULE_IDS.classMethods,
  SIZE_RULE_IDS.classFields,
];

export const JAVA_LINE_LENGTH = 100;

type SizeMessages = Record<keyof typeof SIZE_HELD_MESSAGES, string>;

export function sizeMessages(hint: string, allowed: Allowed): SizeMessages {
  return {
    fileLines: `File has {value} lines (limit {limit}). ${allowed('Split it into files by responsibility.')} ${hint}`,
    lineLength: `Line is {value} characters (limit {limit}). ${allowed('Break it up or extract a named value.')} ${hint}`,
    folderFiles: `Folder has {value} {kind} files directly in it (limit {limit}). ${allowed('Group related files into subfolders (packages in Java).')} ${hint}`,
    folderDepth: `{subject} is {value} levels below {below} (limit {limit}). ${allowed('{advice}')} ${hint}`,
    classMethods: `{name} has {value} methods (limit {limit}). ${allowed('Split it into classes by responsibility.')} ${hint}`,
    classFields: `{name} has {value} fields (limit {limit}). ${allowed('Group related fields into a record or a class of their own.')} ${hint}`,
    recordComponents: `{name} has {value} components (limit {limit}). ${allowed('Group related components into nested records or data classes, or split it by responsibility.')} ${hint}`,
    typeMethods: `{name} has {value} methods (limit {limit}). ${allowed('Split it into types by responsibility.')} ${hint}`,
    structFields: `{name} has {value} fields (limit {limit}). ${allowed('Group related fields into a struct of their own and hold it as one field.')} ${hint}`,
    inheritanceDepth: `{name} extends {value} classes deep (limit {limit}). ${allowed('Hold the shared part as a field and delegate to it instead of extending.')} ${hint}`,
  };
}

export function sizeGrewMessages(hint: string, allowed: Allowed): SizeMessages {
  return {
    fileLines: `File grew from {base} to {value} lines (limit {limit}). ${allowed('Put new code in a new file.')} ${hint}`,
    lineLength: `Line grew from {base} to {value} characters (limit {limit}). ${allowed('Break it up or extract a named value.')} ${hint}`,
    folderFiles: `Folder grew from {base} to {value} {kind} files (limit {limit}). ${allowed('Put the new file in a subfolder.')} ${hint}`,
    folderDepth: `{subject} grew from {base} to {value} levels below {below} (limit {limit}). ${allowed('{advice}')} ${hint}`,
    classMethods: `{name} grew from {base} to {value} methods (limit {limit}). ${allowed('Put the new method in a new class.')} ${hint}`,
    classFields: `{name} grew from {base} to {value} fields (limit {limit}). ${allowed('Put the new field in a new class, or group it with related fields in a record.')} ${hint}`,
    recordComponents: `{name} grew from {base} to {value} components (limit {limit}). ${allowed('Put the new component in a nested record or data class, or split it by responsibility.')} ${hint}`,
    typeMethods: `{name} grew from {base} to {value} methods (limit {limit}). ${allowed('Put the new method on a new type.')} ${hint}`,
    structFields: `{name} grew from {base} to {value} fields (limit {limit}). ${allowed('Put the new field in a struct of its own, or group it with related fields there.')} ${hint}`,
    inheritanceDepth: `{name} now extends {value} classes deep, up from {base} (limit {limit}). ${allowed('Hold the shared part as a field and delegate to it instead of extending.')} ${hint}`,
  };
}

export const SIZE_HELD_MESSAGES = {
  fileLines:
    'File: {value} lines (limit {limit}), allowed because base was {base}; any increase fails.',
  lineLength:
    'Line: {value} characters (limit {limit}), allowed because base was {base}; any increase fails.',
  folderFiles:
    'Folder: {value} {kind} files (limit {limit}), allowed because base was {base}; any increase fails.',
  folderDepth:
    '{subject}: {value} levels below {below} (limit {limit}), allowed because base was {base}; any increase fails.',
  classMethods:
    '{name}: {value} methods (limit {limit}), allowed because base was {base}; any increase fails.',
  classFields:
    '{name}: {value} fields (limit {limit}), allowed because base was {base}; any increase fails.',
  recordComponents:
    '{name}: {value} components (limit {limit}), allowed because base was {base}; any increase fails.',
  typeMethods:
    '{name}: {value} methods (limit {limit}), allowed because base was {base}; any increase fails.',
  structFields:
    '{name}: {value} fields (limit {limit}), allowed because base was {base}; any increase fails.',
  inheritanceDepth:
    '{name}: extends {value} classes deep (limit {limit}), allowed because base was {base}; any increase fails.',
};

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
