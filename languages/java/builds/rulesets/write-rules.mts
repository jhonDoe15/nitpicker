import { readFileSync, realpathSync, writeFileSync, writeSync } from 'node:fs';
import path from 'node:path';
import {
  formattingOf,
  nitpickerCheckstyleConfig,
  reportingCheckstyleConfig,
  unformattedCheckstyle,
  writeGuardRulesets,
} from './rules-plan.mts';
import {
  planText,
  readPlan,
  type RulesPlan,
  writeCheckstyleGuards,
} from '../engine-families/plan-file.mts';
import { enginePlanOf, pmdRulesetsWithEngine } from './engine/pmd-engine.mts';
import { customRulesOnEngine } from '../custom-rules/custom-rules-engine.mts';
import { errorProneOnEngine, errorPronePlanOf } from '../errorprone/errorprone-engine.mts';
import { cpdOnEngine, cpdPlanOf } from '../cpd/cpd-engine.mts';
import { structureEnginePlanOf, structureOnEngine } from '../structure/structure-engine.mts';
import {
  SPOTBUGS_ENGINE_ARGUMENTS,
  SPOTBUGS_HAND_BACK_ARGUMENTS,
  spotbugsPlanOf,
  startSpotbugsOnEngine,
} from '../spotbugs/spotbugs-engine.mts';
import { writtenEmptySpotbugsReport } from '../spotbugs/detectors/spotbugs-plan.mts';
import { checkstyleEnginePlanOf, checkstyleOnEngine } from '../checkstyle/checkstyle-engine.mts';
import { springArchEnginePlanOf, springArchOnEngine } from '../spring-arch/spring-arch-engine.mts';
import { mergeReports } from '../checkstyle/checkstyle-xml.mts';
import { runGradleFamilies } from '../engine-families/gradle-families.mts';

export const PMD_RULESETS_LIST = 'pmd-rulesets.txt';
export const PMD_RUN_RULESETS_LIST = 'pmd-run-rulesets.txt';

function writePmdRulesets(plan: RulesPlan): void {
  const reportDir = planText(plan, 'reportDir');
  const guards = writeGuardRulesets(plan);
  writeFileSync(path.join(reportDir, PMD_RULESETS_LIST), guards.join(','));
  const engine = enginePlanOf(plan['engine'], reportDir, guards);
  if (engine !== undefined) {
    customRulesOnEngine(engine, process.env);
    writeFileSync(
      path.join(reportDir, PMD_RUN_RULESETS_LIST),
      pmdRulesetsWithEngine(engine, process.env, { log: process.stderr }).join(','),
    );
  }
}

function writeSpotbugsEngine(plan: RulesPlan): void {
  const engine = spotbugsPlanOf(plan);
  const started = startSpotbugsOnEngine(engine, process.env, { log: process.stderr });
  const argumentsFile = path.join(engine.reportDir, SPOTBUGS_ENGINE_ARGUMENTS);
  const handBackFile = path.join(engine.reportDir, SPOTBUGS_HAND_BACK_ARGUMENTS);
  if (started === undefined || started.alone) {
    const covered = started?.finish() === true;
    writeFileSync(
      argumentsFile,
      started !== undefined && !covered ? started.handBack.join('\n') : '',
    );
    if (covered) {
      writtenEmptySpotbugsReport(engine.reportDir);
    }
    return;
  }
  writeFileSync(argumentsFile, started.arguments.join('\n'));
  writeSync(1, 'beside\n');
  if (!started.finish()) {
    writeFileSync(handBackFile, started.handBack.join('\n'));
  }
}

function writeCheckstyleConfig(plan: RulesPlan): void {
  const config = nitpickerCheckstyleConfig(readFileSync(planText(plan, 'source'), 'utf8'));
  const formatting = formattingOf(plan['javaStyle']);
  writeFileSync(
    planText(plan, 'output'),
    reportingCheckstyleConfig(
      formatting === 'unformatted' ? unformattedCheckstyle(config, plan['indentation']) : config,
      formatting,
    ),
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
  [
    'spring-arch-engine',
    (plan) => {
      springArchOnEngine(springArchEnginePlanOf(plan), process.env, { log: process.stderr });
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
  [
    'checkstyle-merge',
    (plan) => {
      mergeReports(planText(plan, 'report'), planText(plan, 'engineReport'));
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
