import { COLUMNS } from '../../../../shared/conventions/settings.mts';
import {
  FORMATTER_VERSION,
  IMPORT_FORMS,
  MIN_FILES,
  SAMPLE_LIMIT,
  TEST_SOURCE_GLOB,
  testAndSupportGlobs,
} from './convention-files.mts';

const JAVA_FILE_GLOB = '**/*.java';
const EXPLICIT = 'explicit';

export const JAVA_INDENTATION_ID = 'java.indentation';
export const JAVA_FORMATTER = 'java.formatter';
export const JAVA_LINE_LENGTH_ID = 'java.lineLength';
export const JAVA_FORMATTER_VERSION = 'java.formatterVersion';
export const JAVA_FORMATTER_OPTIONS = 'java.formatterOptions';

const JAVA_INDENTATION = {
  id: JAVA_INDENTATION_ID,
  label: 'Java indentation',
  options: ['2', '4', 'tab'],
  optionLabels: { 2: '2 spaces', 4: '4 spaces', tab: 'tabs' },
  fallback: '2',
  files: [JAVA_FILE_GLOB],
};

/** Voting files a measured Java formatter needs: below 10, a few hand-written files reach the share by chance. */
export const JAVA_FORMATTER_MIN_VOTES = 10;
/**
 * Share of the votes a measured Java formatter needs: formatted code votes 94% or more for its formatter,
 * hand-written code 56% at most. The middle of that gap leaves room for vendored or generated tab-indented
 * files, which vote `none` inside a formatted project.
 */
export const JAVA_FORMATTER_MIN_SHARE = 0.75;

const JAVA_FORMATTERS = {
  id: JAVA_FORMATTER,
  label: 'Java formatter',
  options: ['google', 'palantir', 'spring', 'none'],
  optionLabels: {
    google: 'google-java-format',
    palantir: 'palantir-java-format',
    spring: 'Spring Java Format',
    none: 'no Java formatter runs',
  },
  fallback: 'google',
  minVotes: JAVA_FORMATTER_MIN_VOTES,
  minShare: JAVA_FORMATTER_MIN_SHARE,
  files: [JAVA_FILE_GLOB],
};

const JAVA_FORMATTER_VERSIONS = {
  id: JAVA_FORMATTER_VERSION,
  label: 'Java formatter version',
  options: ['pinned'],
  optionLabels: { pinned: 'the version nitpicker pins' },
  valuePattern: FORMATTER_VERSION,
  range: 'a version such as "2.90.0"',
  fallback: 'pinned',
  hidden: true,
  nameOnly: true,
  files: [JAVA_FILE_GLOB],
};

const JAVA_FORMATTER_FLAGS = {
  id: JAVA_FORMATTER_OPTIONS,
  label: 'Java formatter options',
  kind: 'names',
  fallback: [],
  hidden: true,
  nameOnly: true,
  files: [JAVA_FILE_GLOB],
};

const JAVA_LINE_WIDTH = {
  id: JAVA_LINE_LENGTH_ID,
  label: 'Java line length',
  options: ['100', '120', '140'],
  optionLabels: { 100: '100 columns', 120: '120 columns', 140: '140 columns' },
  fallback: '100',
  minVotes: JAVA_FORMATTER_MIN_VOTES,
  ...COLUMNS,
  files: [JAVA_FILE_GLOB],
};

export const JAVA_WILDCARD_IMPORTS = 'java.wildcardImports';
export const JAVA_TEST_STATIC_IMPORTS = 'java.testStaticImports';
export const JAVA_ASSERTION_HELPERS = 'java.assertionHelpers';

const JAVA_FILES = [JAVA_FILE_GLOB];

const JAVA_IMPORTS = {
  id: JAVA_WILDCARD_IMPORTS,
  label: 'Java imports',
  options: [EXPLICIT, 'wildcard'],
  optionLabels: { [EXPLICIT]: 'explicit only', wildcard: 'wildcards allowed' },
  fallback: EXPLICIT,
  ...IMPORT_FORMS,
  files: JAVA_FILES,
};

const JAVA_TEST_STATIC = {
  id: JAVA_TEST_STATIC_IMPORTS,
  label: 'Java static imports in tests',
  options: [EXPLICIT, 'wildcard'],
  optionLabels: { [EXPLICIT]: 'explicit only', wildcard: 'wildcards allowed' },
  fallback: EXPLICIT,
  ...IMPORT_FORMS,
  files: [`${TEST_SOURCE_GLOB}*.java`],
};

const JAVA_ASSERTIONS = {
  id: JAVA_ASSERTION_HELPERS,
  label: 'Java assertion helpers',
  kind: 'names',
  fallback: [],
  minFiles: MIN_FILES,
  sampleLimit: SAMPLE_LIMIT,
  files: testAndSupportGlobs('java'),
};

export const JAVA_CONVENTIONS = [
  JAVA_FORMATTERS,
  JAVA_FORMATTER_VERSIONS,
  JAVA_FORMATTER_FLAGS,
  JAVA_INDENTATION,
  JAVA_LINE_WIDTH,
  JAVA_IMPORTS,
  JAVA_TEST_STATIC,
  JAVA_ASSERTIONS,
];
