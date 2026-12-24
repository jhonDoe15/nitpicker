import { COLUMNS } from '../../../../shared/conventions/settings.mts';
import { IMPORT_FORMS, MIN_FILES, SAMPLE_LIMIT, testAndSupportGlobs } from './convention-files.mts';

const KOTLIN_FILES = ['**/*.kt'];

export const KOTLIN_INDENTATION = 'kotlin.indentation';
export const KOTLIN_TRAILING_COMMAS = 'kotlin.trailingCommas';
export const KOTLIN_WILDCARD_IMPORTS = 'kotlin.wildcardImports';
export const KOTLIN_LINE_LENGTH = 'kotlin.lineLength';
export const KOTLIN_ASSERTION_HELPERS = 'kotlin.assertionHelpers';
const KOTLIN_DETACHED_WORK_RUNNERS = 'kotlin.detachedWorkRunners';

export const KOTLIN_CONVENTIONS = [
  {
    id: KOTLIN_INDENTATION,
    label: 'Kotlin indentation',
    options: ['2', '4'],
    optionLabels: { 2: '2 spaces', 4: '4 spaces' },
    fallback: undefined,
    files: KOTLIN_FILES,
  },
  {
    id: KOTLIN_TRAILING_COMMAS,
    label: 'Kotlin trailing commas',
    options: ['always', 'never'],
    optionLabels: { always: 'required in wrapped lists', never: 'not used' },
    fallback: 'always',
    files: KOTLIN_FILES,
  },
  {
    id: KOTLIN_WILDCARD_IMPORTS,
    label: 'Kotlin imports',
    options: ['explicit', 'wildcard'],
    optionLabels: { explicit: 'explicit only', wildcard: 'wildcards allowed' },
    fallback: 'explicit',
    ...IMPORT_FORMS,
    files: KOTLIN_FILES,
  },
  {
    id: KOTLIN_LINE_LENGTH,
    label: 'Kotlin line length',
    options: ['100', '120', '140'],
    optionLabels: { 100: '100 columns', 120: '120 columns', 140: '140 columns' },
    fallback: undefined,
    ...COLUMNS,
    files: KOTLIN_FILES,
  },
  {
    id: KOTLIN_ASSERTION_HELPERS,
    label: 'Kotlin assertion helpers',
    kind: 'names',
    fallback: [],
    minFiles: MIN_FILES,
    sampleLimit: SAMPLE_LIMIT,
    files: testAndSupportGlobs('kt'),
  },
  {
    id: KOTLIN_DETACHED_WORK_RUNNERS,
    label: 'Detached-work runners',
    kind: 'names',
    namesMeaning:
      'the names of the functions or scopes that run detached work and handle its failure',
    fallback: [],
    files: [],
  },
];
