import { enumeration, nonEmptyString, projectPath, scope, stringArray } from '../schema-parts.mts';
import {
  exceptionList,
  pathProblemRestriction,
  pythonOwnRestriction,
} from '../exception-schema.mts';
import { DESCRIPTORS } from '../../../languages/descriptors.mts';

const { java: javaLanguage, python: pythonLanguage, go: goLanguage } = DESCRIPTORS;
const {
  formatters: GO_FORMATTERS,
  buildTag: BUILD_TAG,
  keys: GO_SETTING_KEYS,
} = goLanguage.settings;
const {
  binaryName: BINARY_NAME,
  javaKeys: JAVA_KEYS,
  buildTools: JAVA_BUILD_TOOLS,
} = javaLanguage.settings;
const { formatters: KOTLIN_FORMATTERS, keys: KOTLIN_KEYS } = javaLanguage.kotlin;
const {
  environments: ENVIRONMENTS,
  formatters: PYTHON_FORMATTERS,
  testRunners: PYTHON_TEST_RUNNERS,
  keys: SETTING_KEYS,
  typeCheckers: TYPE_CHECKERS,
  windowsAbsolute: WINDOWS_ABSOLUTE,
} = pythonLanguage.settings;

const pythonProperties = {
  environment: {
    description:
      'The tool that manages the environment, or the directory of a virtual environment.',
    anyOf: [{ enum: ENVIRONMENTS }, { pattern: `^/|${WINDOWS_ABSOLUTE.source}` }, projectPath],
  },
  formatter: enumeration('The format check to run.', PYTHON_FORMATTERS),
  testRunner: enumeration('The test runner.', PYTHON_TEST_RUNNERS),
  typeChecker: enumeration('The type checker.', TYPE_CHECKERS),
  importLinter: { description: 'false turns the import-linter check off.', type: 'boolean' },
  sourceRoots: {
    description: 'Directories with the production code.',
    type: 'array',
    minItems: 1,
    items: projectPath,
  },
  entryPoints: {
    description: 'Files that are started or loaded by path and so are never imported.',
    type: 'array',
    items: projectPath,
  },
  blockingGetters: {
    description:
      'Synchronous getters that block an async function, as method names (`get_connection`) or ' +
      'dotted names (`hooks.base.get_connection`); Airflow `get_connection` is built in.',
    type: 'array',
    items: nonEmptyString,
  },
  exceptions: exceptionList(
    'Exceptions for the Python rules that the top-level "exceptions" does not take.',
    [pythonOwnRestriction, pathProblemRestriction],
  ),
};

export const python = scope(
  'Overrides for what nitpicker detects in a Python project (python preset only).',
  SETTING_KEYS,
  pythonProperties,
);

export const kotlin = scope('Kotlin preset settings.', KOTLIN_KEYS, {
  formatter: enumeration('The format check to run; detected when absent.', KOTLIN_FORMATTERS),
  detektConfig: {
    description: 'Path of the detekt config inside the project; detected when absent.',
    ...projectPath,
  },
});

export const java = scope('Java and Kotlin build settings (java and kotlin presets).', JAVA_KEYS, {
  buildTool: enumeration(
    'The build tool when the project has both a pom.xml and a Gradle build: "maven" or "gradle". ' +
      'Without it nitpicker picks Gradle, or Maven when mvnw exists and gradlew does not.',
    JAVA_BUILD_TOOLS,
  ),
  analyzeGeneratedSources: {
    description:
      'Set to true to also analyze generated sources (build-directory roots such as protobuf output, ' +
      'and annotation processor output); default false.',
    type: 'boolean',
  },
  neverReturns: {
    description:
      'Methods that never return normally (they always throw), as "<binary class name>.<method name>", ' +
      'such as "com.example.web.Responses.fail"; a nested class may be written with $ or a dot. A call ' +
      'statement to one ends the path: unqualified from a class that extends that class, or qualified ' +
      "by that class's name. An entry wins over what the body of a project method shows, and it is " +
      'needed for a helper a subclass inherits or may override, and for super calls. Added to the ' +
      'built-in Play 1.x list (play.mvc.Controller methods such as renderJSON, notFound, forbidden, ' +
      'redirect). NP_NULL_ON_SOME_PATH, NP_NULL_ON_SOME_PATH_EXCEPTION, NP_NULL_PARAM_DEREF, ' +
      'NP_NULL_PARAM_DEREF_NONVIRTUAL, NP_NULL_PARAM_DEREF_ALL_TARGETS_DANGEROUS and the review rule ' +
      'pmd/NullBranchFallThrough treat such a call as an exit. Default: only the built-ins.',
    type: 'array',
    uniqueItems: true,
    items: { type: 'string', pattern: BINARY_NAME.source },
  },
});

export const go = scope('Go preset settings.', GO_SETTING_KEYS, {
  formatters: {
    description:
      'The format checks to run; detected from go.mod and the golangci-lint config when absent.',
    type: 'array',
    minItems: 1,
    uniqueItems: true,
    items: { enum: GO_FORMATTERS },
  },
  buildTags: stringArray(
    'Build tags passed as -tags to go vet and go test, such as "integration".',
    {
      items: { type: 'string', pattern: BUILD_TAG.source },
    },
  ),
});
