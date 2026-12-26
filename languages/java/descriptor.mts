import { treeSpans } from '../../core/tooling/tree-sitter/spans/tree-spans.mts';
import type { ConventionDefinition } from '../../core/conventions/typed/convention-types.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { isJavaTouchedRule } from './catalog/touched-rules.mts';
import { GRADLE_PRESETS, JAVA_TOOLS } from './catalog/gradle-presets.mts';
import {
  BUILD_DECLARED_TOOLS,
  PROJECT_TOOL_CONFIGS,
  styleToolsOf,
} from '../../core/tooling/runner-language/precedence-tools.mts';
import {
  JAVA_EXCEPTION_RULES,
  NATIVE_LINE_LENGTH,
  validateJavaConfig,
} from './catalog/java-config.mts';
import { buildRunsPreset, describeJavaBuild, JAVA_BUILD_TOOLS } from './catalog/java-build.mts';
import { KOTLIN_EXCEPTION_RULES } from './catalog/kotlin/rules/kotlin-rule-list.mts';
import {
  KOTLIN_DEPRECATED_RULES,
  KOTLIN_FORMATTERS,
  KOTLIN_KEYS,
  withKotlinRuleAliases,
} from './catalog/kotlin/kotlin-settings.mts';
import { DETEKT_RULE, validateKotlinOptions } from './catalog/kotlin/kotlin-exceptions.mts';
import {
  JAVA_KEYS,
  rejectMissingConfiguredBuild,
  validateJavaBuildSetting,
} from './catalog/settings/build-tool-setting.mts';
import {
  BINARY_NAME,
  SPRING_KEYS,
  SPRING_ROLES,
  validateSpringOptions,
} from './catalog/settings/spring-roles.mts';
import { JAVA_CONVENTIONS } from './catalog/conventions/java-conventions.mts';
import { KOTLIN_CONVENTIONS } from './catalog/conventions/kotlin-conventions.mts';
import { configuredJavaBuildTool, gradleHeadCone } from './catalog/discovery/head-cone.mts';
import {
  hasGradleSettings,
  hasJvmSources,
  includedBuilds,
  includedSourceBuilds,
  includesSubprojects,
} from './catalog/discovery/included-builds.mts';
import {
  BUILD_LOGIC_FOLDERS,
  gradleAppliesKotlin,
  projectFiles,
} from './catalog/discovery/kotlin-plugin.mts';

const KOTLIN = 'kotlin';

function validate(config: NitpickerConfig): void {
  if (config.preset !== undefined && GRADLE_PRESETS.includes(config.preset)) {
    validateJavaConfig(config);
  }
  validateKotlinOptions(config);
  validateJavaBuildSetting(config);
  validateSpringOptions(config);
}

export const descriptor = {
  validate,
  isTouchedRule: isJavaTouchedRule,
  spanCommands: [
    {
      command: 'java-structure',
      extensions: ['.java'],
      input: 'paths' as const,
    },
    { extensions: ['.kt', '.kts'], read: treeSpans('kotlin') },
  ],
  conventions: (preset: string): readonly ConventionDefinition[] =>
    preset === KOTLIN ? [...JAVA_CONVENTIONS, ...KOTLIN_CONVENTIONS] : JAVA_CONVENTIONS,
  settings: {
    presets: GRADLE_PRESETS,
    tools: JAVA_TOOLS,
    exceptionRules: JAVA_EXCEPTION_RULES,
    nativeLineLength: NATIVE_LINE_LENGTH,
    projectToolConfigs: PROJECT_TOOL_CONFIGS,
    buildDeclaredTools: BUILD_DECLARED_TOOLS,
    styleToolsOf,
    javaKeys: JAVA_KEYS,
    buildTools: JAVA_BUILD_TOOLS,
    rejectMissingConfiguredBuild,
    springKeys: SPRING_KEYS,
    springRoles: SPRING_ROLES,
    binaryName: BINARY_NAME,
  },
  kotlin: {
    exceptionRules: KOTLIN_EXCEPTION_RULES,
    deprecatedRules: KOTLIN_DEPRECATED_RULES,
    detektRule: DETEKT_RULE,
    formatters: KOTLIN_FORMATTERS,
    keys: KOTLIN_KEYS,
    withRuleAliases: (config: unknown): unknown => withKotlinRuleAliases(config),
  },
  discovery: {
    buildLogicFolders: BUILD_LOGIC_FOLDERS,
    configuredJavaBuildTool,
    gradleAppliesKotlin,
    gradleHeadCone,
    hasGradleSettings,
    hasJvmSources,
    includedBuilds,
    includedSourceBuilds,
    includesSubprojects,
    projectFiles,
  },
  init: { buildRunsPreset, describeJavaBuild },
};
