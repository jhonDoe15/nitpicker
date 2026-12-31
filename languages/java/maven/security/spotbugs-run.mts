import { javaCommand } from '../maven-command.mts';
import { existsSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runJava } from '../programs/java-command.mts';
import type { SourceModule } from '../compile-sets/compiler-types.mts';
import {
  NITPICKER_SPOTBUGS,
  spotbugsArguments,
} from '../../adapters/tool-config/declared/spotbugs-declared.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import type { ToolClasspaths } from '../typed/kotlin-types.mts';
import { analyzesGenerated } from '../generated/generated-roots.mts';
import { handWrittenClasses, type SpotbugsTargets } from '../generated/spotbugs-targets.mts';
import { spotbugsLaunch } from './spotbugs-launch.mts';
import {
  SPOTBUGS_SARIF,
  writtenEmptySpotbugsReport,
} from '../../builds/spotbugs/detectors/spotbugs-plan.mts';
import {
  type SpotbugsEngineStart,
  withoutSpotbugsEngineReport,
} from '../../builds/spotbugs/spotbugs-engine.mts';
import { OWN_SETTINGS_REASON } from '../../builds/spotbugs/results/spotbugs-engine-notice.mts';
import { classFiles } from '../../builds/class-file/class-file.mts';
import { mainClassFolders, type WithAnsweredSets } from '../compile-sets/answered-sets.mts';
import { javaFiles } from '../lint/java-files.mts';
import { EMPTY_SARIF } from '../results/empty-sarif.mts';
import {
  existingEntries,
  noteLeftToSpotbugs,
  startSpotbugsEngine,
  type SpotbugsEngineInput,
} from './spotbugs-engine-plan.mts';

type SpotbugsOptions = {
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly module: SourceModule & WithAnsweredSets & { readonly buildDirectory?: string };
  readonly configs: unknown;
  readonly auxClasspath?: readonly string[];
  readonly engine?: SpotbugsEngineInput | undefined;
  readonly leftBecause?: string | undefined;
};

function emptyOutput(module: SpotbugsOptions['module']): boolean {
  return mainClassFolders(module).every(
    (folder) => !existsSync(folder) || readdirSync(folder).length === 0,
  );
}

function resourcesOnly(module: SpotbugsOptions['module']): boolean {
  return (
    mainClassFolders(module).every((folder) => classFiles(folder).length === 0) &&
    javaFiles(module.sourceRoots.filter((root) => existsSync(root))).length === 0
  );
}

function analyzedTargets(options: SpotbugsOptions): SpotbugsTargets | undefined {
  const { module, reportDir, configs, spawn, timeoutMs } = options;
  return analyzesGenerated(configs)
    ? undefined
    : handWrittenClasses({ module, reportDir, spawn, timeoutMs });
}

function settingsNextToEngine(
  { module, reportDir, configs, engine, leftBecause }: SpotbugsOptions,
  auxiliary: readonly string[],
): { settings: readonly string[]; started: SpotbugsEngineStart | undefined } {
  const declared = fieldOf(fieldOf(configs, 'spotbugs'), 'arguments');
  const settings = textsOf(declared ?? spotbugsArguments(NITPICKER_SPOTBUGS));
  const reason = leftBecause ?? (declared === undefined ? undefined : OWN_SETTINGS_REASON);
  if (reason !== undefined) {
    noteLeftToSpotbugs(reportDir, reason);
  }
  const started =
    reason === undefined
      ? startSpotbugsEngine(
          {
            module,
            reportDir,
            auxiliary: [...new Set(auxiliary)],
            analyzeGenerated: analyzesGenerated(configs),
          },
          engine,
        )
      : undefined;
  return { settings, started };
}

function analyzeNextToEngine(
  started: SpotbugsEngineStart | undefined,
  analyze: (added: readonly string[]) => void,
): void {
  analyze(started?.arguments ?? []);
  if (started?.finish() === false) {
    analyze(started.handBack);
  }
}

function spotbugsAnalysis(
  options: SpotbugsOptions,
  files: { settings: readonly string[]; targets: SpotbugsTargets | undefined; auxiliary: string[] },
): (added: readonly string[]) => void {
  const { module, reportDir, tools, spawn, timeoutMs } = options;
  const { settings, targets, auxiliary } = files;
  const report = path.join(reportDir, SPOTBUGS_SARIF);
  const folders = mainClassFolders(module).filter((folder) => existsSync(folder));
  const aux = targets === undefined ? auxiliary : [...auxiliary, ...folders];
  const auxClasspathFile = path.join(reportDir, 'spotbugs-aux-classpath.txt');
  writeFileSync(auxClasspathFile, [...new Set(aux)].join('\n'));
  return (added) => {
    runJava({
      java: javaCommand('java', options.engine?.environment),
      tool: 'SpotBugs',
      classpath: tools['spotbugs'],
      mainClass: 'edu.umd.cs.findbugs.FindBugs2',
      ...spotbugsLaunch({
        module,
        report,
        tools,
        settings,
        engine: added,
        auxClasspathFile: aux.length === 0 ? undefined : auxClasspathFile,
        targets: targets === undefined ? folders : ['-analyzeFromFile', targets.list],
      }),
      cwd: module.basedir,
      accept: () => existsSync(report),
      spawn,
      timeoutMs,
    });
  };
}

function withoutTargets(options: SpotbugsOptions, started: SpotbugsEngineStart | undefined): void {
  if (started?.alone !== true) {
    started?.finish();
  }
  withoutSpotbugsEngineReport(options.reportDir);
  writeFileSync(path.join(options.reportDir, SPOTBUGS_SARIF), EMPTY_SARIF);
}

function writtenWhenNoClass({ module, reportDir }: SpotbugsOptions): boolean {
  if (!(emptyOutput(module) || resourcesOnly(module))) {
    return false;
  }
  writeFileSync(path.join(reportDir, SPOTBUGS_SARIF), EMPTY_SARIF);
  return true;
}

type EngineOutcome = 'covered' | 'beside' | { readonly handBack: readonly string[] };

function engineOutcome(reportDir: string, started?: SpotbugsEngineStart): EngineOutcome {
  if (started?.alone !== true) {
    return 'beside';
  }
  if (!started.finish()) {
    return { handBack: started.handBack };
  }
  writtenEmptySpotbugsReport(reportDir);
  return 'covered';
}

type Remaining = {
  readonly settings: ReturnType<typeof settingsNextToEngine>['settings'];
  readonly started: SpotbugsEngineStart | undefined;
  readonly outcome: EngineOutcome;
  readonly auxiliary: string[];
};

function analyzedRemaining(options: SpotbugsOptions, remaining: Remaining): void {
  const { settings, started, outcome, auxiliary } = remaining;
  const targets = analyzedTargets(options);
  if (targets?.empty === true) {
    withoutTargets(options, started);
    return;
  }
  const analyze = spotbugsAnalysis(options, { settings, targets, auxiliary });
  if (typeof outcome === 'object') {
    analyze(outcome.handBack);
  } else {
    analyzeNextToEngine(started, analyze);
  }
}

export function runSpotbugs(options: SpotbugsOptions): void {
  withoutSpotbugsEngineReport(options.reportDir);
  if (writtenWhenNoClass(options)) {
    return;
  }
  const auxiliary = existingEntries(mainClassFolders(options.module), options.auxClasspath ?? []);
  const { settings, started } = settingsNextToEngine(options, auxiliary);
  const outcome = engineOutcome(options.reportDir, started);
  if (outcome !== 'covered') {
    analyzedRemaining(options, { settings, started, outcome, auxiliary });
  }
}
