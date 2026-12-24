import path from 'node:path';
import { runFormat } from '../format/maven-format.mts';
import { runCheckstyle, runPmd, runSpotbugs } from '../maven-lint.mts';
import { archunitMatcher } from '../maven-tests.mts';
import { withDeclaredSpring, withFeatureFolders } from '../spring/arch-rules-gate.mts';
import { moduleManifest, usesReactor, writeManifest } from '../manifest/maven-manifest.mts';
import { ownSourceRoots } from '../../adapters/red-base/tests-failed.mts';
import { runErrorProne } from '../errorprone/maven-errorprone.mts';
import { parserJava, sourceLevel } from '../jdk/maven-jdk.mts';
import { analyzeKotlinModule } from '../kotlin/kotlin-module.mts';
import { KOTLIN_REASON } from '../../builds/spotbugs/results/spotbugs-engine-notice.mts';
import { runToolsConcurrently } from '../parallel/concurrent-tools.mts';
import { runJdeps, runStructure } from '../parallel/module-metrics.mts';
import { runModuleChecks, runModuleCoverage } from '../parallel/module-tasks.mts';
import {
  ENGINE_FAMILIES,
  engineFamiliesOn,
  runEngineFamilies,
} from '../parallel/families/engine-families.mts';
import { jacocoExecFiles, readTestRuns } from '../quick/maven-test-phase.mts';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import {
  fieldOf,
  fieldsOf,
  optionalText,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import {
  MAVEN_REPORT_DIRECTORY,
  type Classpaths,
  type MavenModule,
} from '../typed/maven-values.mts';
import type { SpotbugsEngineInput } from '../security/spotbugs-engine-plan.mts';

type ModuleOptions = Readonly<Record<string, unknown>>;
type ModuleRequest = ModuleOptions & {
  readonly module: MavenModule;
  readonly classpaths: Classpaths;
  readonly pinned: unknown;
};
type SourceTask = {
  readonly run: unknown;
  readonly url: string;
  readonly name: string;
  readonly options: ModuleOptions;
};

const LINT_URL = textOf(checkoutModuleUrl(new URL('../maven-lint.mjs', import.meta.url)).href);
const FORMAT_URL = textOf(
  checkoutModuleUrl(new URL('../format/maven-format.mjs', import.meta.url)).href,
);
const ERRORPRONE_URL = textOf(
  checkoutModuleUrl(new URL('../errorprone/maven-errorprone.mjs', import.meta.url)).href,
);
const METRICS_URL = textOf(
  checkoutModuleUrl(new URL('../parallel/module-metrics.mjs', import.meta.url)).href,
);
const FAMILIES_URL = textOf(
  checkoutModuleUrl(new URL('../parallel/families/engine-families.mjs', import.meta.url)).href,
);
const TASKS_URL = textOf(
  checkoutModuleUrl(new URL('../parallel/module-tasks.mjs', import.meta.url)).href,
);

function sourceTask(
  tool: { readonly name: string },
  url: string,
  options: ModuleOptions,
): SourceTask {
  return { run: tool, url, name: tool.name, options };
}

function withoutFunctions(options: ModuleOptions): ModuleOptions {
  return Object.fromEntries(
    Object.entries(options).filter(
      ([name, value]) => name === 'spawn' || typeof value !== 'function',
    ),
  );
}

function coverageTasks(options: ModuleOptions, coverageModule: unknown): SourceTask[] {
  const coverage = options['coverage'];
  if (coverage === undefined) {
    return [];
  }
  const task = withoutFunctions({ ...options, ...fieldsOf(coverage), module: coverageModule });
  return [sourceTask(runModuleCoverage, TASKS_URL, task)];
}

function insideBuild(entries: readonly string[], root: string): string[] {
  const base = path.resolve(root);
  return entries.filter((entry) => path.resolve(entry).startsWith(`${base}${path.sep}`));
}

function besideKotlin(kotlin: unknown): boolean {
  return fieldOf(kotlin, 'auxClasspath') !== undefined;
}

function spotbugsEngineInput(
  options: ModuleOptions,
  kotlin: unknown,
): SpotbugsEngineInput | undefined {
  const environment = options['environment'];
  if (besideKotlin(kotlin) || typeof environment !== 'object' || environment === null) {
    return undefined;
  }
  return {
    compileClasspath: textsOf(fieldOf(options['classpaths'], 'mainCompile')),
    environment: Object.fromEntries(
      Object.entries(environment).map(([name, value]) => [name, optionalText(value)]),
    ),
  };
}

export function familyTasks(request: {
  readonly together: boolean;
  readonly structure: ModuleOptions;
  readonly checkstyle: ModuleOptions;
  readonly checks: ModuleOptions;
  readonly errorProne: ModuleOptions;
  readonly pmd: ModuleOptions;
}): SourceTask[] {
  const { together, structure, checkstyle, checks, errorProne, pmd } = request;
  return together
    ? [
        sourceTask(runEngineFamilies, FAMILIES_URL, {
          structure,
          checkstyle,
          checks,
          errorProne,
          pmd,
        }),
      ]
    : [
        sourceTask(runErrorProne, ERRORPRONE_URL, errorProne),
        sourceTask(runPmd, LINT_URL, pmd),
        sourceTask(runCheckstyle, LINT_URL, checkstyle),
        sourceTask(runStructure, METRICS_URL, structure),
      ];
}

export function spotbugsTask(base: object, options: ModuleOptions): SourceTask {
  const { kotlin, classpaths } = options;
  return sourceTask(runSpotbugs, LINT_URL, {
    ...base,
    module: fieldOf(kotlin, 'spotbugsModule'),
    auxClasspath:
      fieldOf(kotlin, 'auxClasspath') ??
      insideBuild(textsOf(fieldOf(classpaths, 'mainCompile')), textOf(options['projectRoot'])),
    engine: spotbugsEngineInput(options, kotlin),
    ...(besideKotlin(kotlin) ? { leftBecause: KOTLIN_REASON } : {}),
  });
}

function runSourceTools(options: ModuleOptions): void {
  const { module, reportDir, tools, classpaths, configs, pinned, kotlin, style } = options;
  const base = {
    module,
    reportDir,
    tools,
    configs,
    timeoutMs: options['timeoutMs'],
    environment: options['environment'],
  };
  const coverageModule = fieldOf(kotlin, 'coverageModule');
  const checks = withoutFunctions({ ...options, coverageModule });
  const checkstyle = { ...base, pinned, style };
  const together = engineFamiliesOn(options['environment']);
  const families = familyTasks({
    together,
    structure: base,
    checkstyle,
    checks,
    errorProne: { ...base, classpaths },
    pmd: {
      ...base,
      classpaths,
      spring: fieldOf(kotlin, 'spring'),
      springRules: options['springRules'],
      reactor: options['reactor'],
    },
  });
  const tasks = [
    ...coverageTasks(options, coverageModule),
    ...families,
    spotbugsTask(base, { ...options, kotlin }),
    sourceTask(runModuleChecks, TASKS_URL, { ...checks, [ENGINE_FAMILIES]: together }),
    sourceTask(runFormat, FORMAT_URL, {
      ...base,
      javaStyle: fieldOf(style, 'javaStyle'),
      formatterFlags: fieldOf(style, 'formatterFlags'),
    }),
    sourceTask(runJdeps, METRICS_URL, base),
  ];
  callUntyped(runToolsConcurrently, tasks, { spawn: options['spawn'] });
}

function analyzeSources(options: ModuleOptions): unknown {
  const kotlin = callUntyped(analyzeKotlinModule, {
    ...options,
    options: options['kotlinOptions'],
  });
  runSourceTools({ ...options, kotlin: { ...fieldsOf(kotlin), spring: options['spring'] } });
  return kotlin;
}

function moduleManifestOf({ module, classpaths, pinned, ...options }: ModuleRequest): unknown {
  return callUntyped(
    withFeatureFolders,
    callUntyped(
      withDeclaredSpring,
      callUntyped(moduleManifest, { module, classpaths, pinned }),
      options['spring'],
    ),
    options['featureFolders'],
  );
}

export function staleOutputs(module: MavenModule): string[] {
  return [
    path.join(module.basedir, MAVEN_REPORT_DIRECTORY),
    ...textsOf(callUntyped(jacocoExecFiles, module)).filter((file) =>
      file.startsWith(`${module.buildDirectory}${path.sep}`),
    ),
  ];
}

export function analyzeModule(options: ModuleRequest): unknown {
  const { module, classpaths } = options;
  const reportDir = path.join(module.basedir, MAVEN_REPORT_DIRECTORY);
  const isArchunit = callUntyped(archunitMatcher, module['archunitIncludes']);
  const manifest = moduleManifestOf(options);
  const runs = callUntyped(readTestRuns, {
    ...options,
    reportDir,
    isArchunit,
    testRuntime: classpaths.testRuntime,
  });
  const failure = fieldOf(runs, 'failure');
  const testsSkipped = options['testsSkipped'] === true;
  const kotlin = analyzeSources({
    ...options,
    reportDir,
    spring: fieldOf(manifest, 'spring'),
    springArch: fieldOf(manifest, 'springArch'),
    reactor: usesReactor(classpaths),
    coverage:
      failure === undefined && !testsSkipped && options['quick'] !== true
        ? { testsRan: fieldOf(runs, 'testsRan'), archunitIncludes: module['archunitIncludes'] }
        : undefined,
  });
  const sourceJava = callUntyped(parserJava, {
    level: callUntyped(sourceLevel, module['compiler']),
    environment: options['environment'],
  });
  const written = { ...fieldsOf(manifest), ...fieldsOf(fieldOf(kotlin, 'manifest')), sourceJava };
  callUntyped(writeManifest, {
    reportDir,
    manifest: written,
    testsFailed: failure !== undefined || testsSkipped,
  });
  return failure === undefined
    ? undefined
    : { ...fieldsOf(failure), roots: ownSourceRoots(written) };
}
