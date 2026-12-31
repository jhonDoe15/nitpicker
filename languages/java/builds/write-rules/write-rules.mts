import { readFileSync, realpathSync, writeFileSync, writeSync } from 'node:fs';
import path from 'node:path';
import {
  formattingOf,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
} from '../checkstyle/checkstyle-config.mts';
import { layerCheckstyle } from '../../adapters/tool-config/checkstyle/checkstyle-layers.mts';
import { unformattedCheckstyle } from '../../adapters/tool-config/checkstyle/unformatted-checks.mts';
import {
  planText,
  readPlan,
  type RulesPlan,
  writeCheckstyleGuards,
} from '../rulesets/plan-file.mts';
import { writePmdGuards, writeRunRulesets } from '../rulesets/pmd-guards.mts';
import { pmdAndCustomRulesOnEngine } from '../custom-rules/pmd-and-custom-rules.mts';
import { errorProneOnEngine, errorPronePlanOf } from '../errorprone/errorprone-engine.mts';
import { cpdOnEngine, cpdPlanOf } from '../cpd/cpd-engine.mts';
import { structureEnginePlanOf, structureOnEngine } from '../structure/structure-engine.mts';
import {
  SPOTBUGS_ENGINE_ARGUMENTS,
  SPOTBUGS_HAND_BACK_ARGUMENTS,
  spotbugsPlanOf,
  withoutSpotbugsEngineReport,
  type SpotbugsEngineStart,
  startSpotbugsOnEngine,
} from '../spotbugs/spotbugs-engine.mts';
import {
  KOTLIN_REASON,
  leftToSpotbugs,
  OWN_SETTINGS_REASON,
  processorArgumentReason,
} from '../spotbugs/results/spotbugs-engine-notice.mts';
import { writtenEmptySpotbugsReport } from '../spotbugs/detectors/spotbugs-plan.mts';
import { checkstyleEnginePlanOf, checkstyleOnEngine } from '../checkstyle/checkstyle-engine.mts';
import { springArchEnginePlanOf, springArchOnEngine } from '../spring-arch/spring-arch-engine.mts';
import { classEdgesOnEngine, classEdgesPlanOf } from '../classes/class-edges-engine.mts';
import { writeJavaFormatAnswer } from '../format/format-engine.mts';
import { forbiddenApisOnEngine, forbiddenApisPlanOf } from '../forbidden/forbidden-engine.mts';
import { optionalText } from '../../../../shared/values/readers.mts';
import { runGradleFamilies } from '../engine-families/gradle-families.mts';

function writePmdRulesets(plan: RulesPlan): void {
  const { reportDir, engine } = writePmdGuards(plan);
  if (engine !== undefined) {
    writeRunRulesets(
      reportDir,
      pmdAndCustomRulesOnEngine({ pmd: engine, custom: engine }, process.env, {
        log: process.stderr,
      }),
    );
  }
}

function writeSpotbugsAlone(reportDir: string, started: SpotbugsEngineStart | undefined): void {
  const covered = started?.finish() === true;
  writeFileSync(
    path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS),
    started !== undefined && !covered ? started.handBack.join('\n') : '',
  );
  if (covered) {
    writtenEmptySpotbugsReport(reportDir);
  }
}

function writeSpotbugsBeside(reportDir: string, started: SpotbugsEngineStart): void {
  writeFileSync(path.join(reportDir, SPOTBUGS_ENGINE_ARGUMENTS), started.arguments.join('\n'));
  writeSync(1, 'beside\n');
  if (!started.finish()) {
    writeFileSync(path.join(reportDir, SPOTBUGS_HAND_BACK_ARGUMENTS), started.handBack.join('\n'));
  }
}

function writeSpotbugsEngine(plan: RulesPlan): void {
  const engine = spotbugsPlanOf(plan);
  const started = startSpotbugsOnEngine(engine, process.env, { log: process.stderr });
  if (started === undefined || started.alone) {
    writeSpotbugsAlone(engine.reportDir, started);
    return;
  }
  writeSpotbugsBeside(engine.reportDir, started);
}

function leftReason(plan: RulesPlan): string {
  const cause = planText(plan, 'cause');
  switch (cause) {
    case 'kotlin':
      return KOTLIN_REASON;
    case 'settings':
      return OWN_SETTINGS_REASON;
    case 'classes':
      return 'SpotBugs reads class folders that compileJava does not write';
    case 'processors':
      return processorArgumentReason(planText(plan, 'detail'));
    default:
      throw new Error(`unknown cause to leave a module to SpotBugs: ${cause}`);
  }
}

function writeSpotbugsLeft(plan: RulesPlan): void {
  const reportDir = planText(plan, 'reportDir');
  const reason = leftReason(plan);
  withoutSpotbugsEngineReport(reportDir);
  leftToSpotbugs(reportDir, reason, {
    log: process.stderr,
    module: optionalText(plan['module']),
  });
}

function writeCheckstyleConfig(plan: RulesPlan): void {
  const config = nitpickerCheckstyleConfig(readFileSync(planText(plan, 'source'), 'utf8'));
  const formatting = formattingOf(plan['javaStyle']);
  const nitpickerText = reportingCheckstyleConfig(
    formatting === 'unformatted' ? unformattedCheckstyle(config, plan['indentation']) : config,
    formatting,
  );
  const project = optionalText(plan['project']);
  writeFileSync(
    planText(plan, 'output'),
    project === undefined
      ? nitpickerText
      : layerCheckstyle({
          nitpickerText,
          projectText: readFileSync(project, 'utf8'),
          projectWins: plan['projectWins'] !== false,
        }),
  );
}

const WRITERS = new Map<string, (plan: RulesPlan) => void>([
  ['pmd-guards', writePmdRulesets],
  [
    'errorprone-engine',
    (plan) => {
      errorProneOnEngine(errorPronePlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  [
    'cpd-engine',
    (plan) => {
      cpdOnEngine(cpdPlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  [
    'structure-engine',
    (plan) => {
      structureOnEngine(structureEnginePlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  ['spotbugs-engine', writeSpotbugsEngine],
  ['spotbugs-left', writeSpotbugsLeft],
  [
    'spring-arch-engine',
    (plan) => {
      springArchOnEngine(springArchEnginePlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  [
    'forbidden-apis-engine',
    (plan) => {
      forbiddenApisOnEngine(forbiddenApisPlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  [
    'class-edges-engine',
    (plan) => {
      classEdgesOnEngine(classEdgesPlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  [
    'java-format-engine',
    (plan) => {
      writeJavaFormatAnswer(plan, process.env, { log: process.stderr });
    },
  ],
  ['checkstyle-config', writeCheckstyleConfig],
  ['checkstyle-guards', writeCheckstyleGuards],
  [
    'checkstyle-engine',
    (plan) => {
      checkstyleOnEngine(checkstyleEnginePlanOf(plan), process.env, { log: process.stderr });
    },
  ],
  [
    'engine-families',
    (plan) => {
      runGradleFamilies(plan, process.env, { log: process.stderr });
    },
  ],
]);

export function writeRules(kind: string | undefined, plan: RulesPlan): void {
  const write = kind === undefined ? undefined : WRITERS.get(kind);
  if (write === undefined) {
    throw new Error(`unknown rule configuration kind: ${String(kind)}`);
  }
  write(plan);
}

export function main([kind, planFile]: readonly string[]): void {
  writeRules(kind, readPlan(planFile ?? ''));
}

if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === import.meta.filename) {
  main(process.argv.slice(2));
}
