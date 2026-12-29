import type { LanguageEntry } from '../../core/languages/language-entry.mts';
import { analyzersOf } from '../../shared/values/analyzers.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { fieldOf, optionalText, textsOf } from '../../shared/values/readers.mts';
import { GRADLE_PRESETS } from './catalog/gradle-presets.mts';
import {
  configuredRunnerAnalyzer,
  type StyleFiles,
} from '../../core/tooling/runner-language/configured-analyzer.mts';
import { JAVA_CONFIGURATION } from './adapters/java-policy.mts';
import { javaHeadFacts } from './adapters/facts/head-facts.mts';
import { createJavaAnalyzer } from './adapters/java-analyzer.mts';
import { kotlinStyleFiles } from './adapters/kotlin/kotlin-tools.mts';
import { fixJvm } from './fix/jvm-fix.mts';
import { errorProneRecipes } from './fix/errorprone/recipes/error-prone-recipes.mts';
import { JVM_RECIPES } from './fix/recipes/jvm-recipes.mts';
import {
  MEASURED_JAVA_CONVENTIONS,
  MEASURED_KOTLIN_CONVENTIONS,
} from './conventions/measured-conventions.mts';
import { javaProjectStyle } from './conventions/java-project-style.mts';
import { kotlinStyle } from './conventions/kotlin-style.mts';
import { jvmNotices } from './adapters/notices/jvm-notices.mts';
import { startGradleDaemon } from './adapters/gradle-wrapper/prestart/gradle-prestart.mts';
import { prestartEnvironment } from './adapters/gradle-wrapper/prestart/gradle-prestart-environment.config.mts';
import { shortRunEnvironment } from './maven/parallel/slots/tool-slots.mts';
import { javaDoctor } from './doctor/java-doctor.mts';

const KOTLIN = 'kotlin';
const JAVA_CONVENTIONS = { definitions: MEASURED_JAVA_CONVENTIONS, styles: [javaProjectStyle] };
const KOTLIN_CONVENTIONS = {
  definitions: [...MEASURED_JAVA_CONVENTIONS, ...MEASURED_KOTLIN_CONVENTIONS],
  styles: [javaProjectStyle, kotlinStyle],
};

function styleFilesOf(config: NitpickerConfig): StyleFiles | undefined {
  return config.preset === KOTLIN
    ? (policyRoot) => textsOf(kotlinStyleFiles(config, policyRoot))
    : undefined;
}

export const entry: LanguageEntry = {
  doctor: javaDoctor,
  analyzers: (config) => analyzersOf([createJavaAnalyzer({ kotlin: config.preset === KOTLIN })]),
  configureAnalyzer: (analyzer, config) =>
    configuredRunnerAnalyzer(analyzer, config, {
      names: GRADLE_PRESETS,
      styleFiles: () => styleFilesOf(config),
      languageOptions: ({ kotlin, java }) => ({ kotlin, java }),
      language: JAVA_CONFIGURATION,
    }),
  fix: fixJvm,
  headFacts: (projectRoot, config, host) => {
    startGradleDaemon(projectRoot, {
      buildTool: optionalText(fieldOf(config.java, 'buildTool')),
      environment:
        fieldOf(host, 'quick') === true
          ? shortRunEnvironment(prestartEnvironment(), 'JAVA_TOOL_OPTIONS')
          : prestartEnvironment(),
    });
    return javaHeadFacts(projectRoot, config, host);
  },
  notices: jvmNotices,
  recipes: [...JVM_RECIPES, ...errorProneRecipes(new Map())],
  conventions: (preset) => (preset === KOTLIN ? KOTLIN_CONVENTIONS : JAVA_CONVENTIONS),
};
