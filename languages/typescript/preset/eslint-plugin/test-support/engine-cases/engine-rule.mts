import type { Linter, Rule } from 'eslint';
import {
  isWithoutTypes,
  type EngineFinding,
} from '../../../../../../shared/engine/engine-rows.mts';
import { fieldsOf, listOf, type Fields } from '../../../../../../shared/values/readers.mts';
import { readRuleData } from '../../../eslint-config/registry/data/rule-data.mts';
import { offeredOf, offerOf, type Offered } from '../../replay/replay-fixes.mts';
import { projectOf } from './answers/case-files.mts';
import { engineAnswers, type Answer } from './answers/engine-answers.mts';
import { engineCases, type EngineCase, type RuleTests } from './answers/engine-case.mts';
import { namedMessage } from './message-ids.mts';
import { outputsIn } from './offers.mts';

type Announced = { readonly fixable?: unknown; readonly hasSuggestions?: unknown };

const NO_OFFERS: Offered = offeredOf(undefined, []);

export type EngineRun = {
  readonly name: string;
  readonly rule: Rule.RuleModule;
  readonly config: Linter.Config;
  readonly tests: RuleTests;
  readonly policy: Fields;
};

function keyOf(code: string, filename: string | undefined, options: readonly unknown[]): string {
  return JSON.stringify([code.replace(/^\uFEFF/u, ''), filename ?? '', options]);
}

function isFinding(row: EngineFinding, tested: EngineCase): boolean {
  if (!(row.rule.startsWith('!') || row.rule.startsWith('_'))) {
    return true;
  }
  if (isWithoutTypes(row) && projectOf(tested) === undefined) {
    return false;
  }
  throw new Error(`The engine did not check the case: ${row.rule} ${row.message}`);
}

function metaInRegistry(name: string): Fields {
  const { plugins } = fieldsOf(readRuleData());
  const { rules } = fieldsOf(fieldsOf(plugins)['nitpicker']);
  return fieldsOf(fieldsOf(fieldsOf(rules)[name])['meta']);
}

function exceeds({ fix, suggest }: Offered, { fixable, hasSuggestions }: Announced): boolean {
  return (
    (fix !== undefined && fixable === undefined) || (suggest.length > 0 && hasSuggestions !== true)
  );
}

function reportOf(row: EngineFinding, { name, rule }: EngineRun): Rule.ReportDescriptor {
  const start = { line: row.line, column: row.column - 1 };
  const loc =
    row.end === undefined
      ? start
      : { start, end: { line: row.end.line, column: row.end.column - 1 } };
  const named = namedMessage(rule.meta?.messages ?? {}, row.message);
  const [fix, suggest] = listOf(row.offered);
  const offered = offeredOf(fix, suggest);
  const kept = exceeds(offered, rule.meta ?? {}) ? NO_OFFERS : offered;
  if (kept === NO_OFFERS && exceeds(offered, metaInRegistry(name))) {
    throw new Error(`The engine offers a change that the rule ${name} does not announce.`);
  }
  return { ...(named ?? { message: row.message }), loc, ...offerOf(kept) };
}

function answersByCase({ name, config, tests, policy }: EngineRun): Map<string, Answer[]> {
  const byCase = new Map<string, Answer[]>();
  for (const answer of engineAnswers({ rule: name, policy }, engineCases(config, tests))) {
    const { code, filename, options } = answer.tested;
    const key = keyOf(code, filename, options);
    const same = byCase.get(key);
    if (same === undefined) {
      byCase.set(key, [answer]);
    } else {
      same.push(answer);
    }
  }
  return byCase;
}

export function engineRule(run: EngineRun): Rule.RuleModule {
  const { defaultOptions: _defaults, ...meta } = run.rule.meta ?? {};
  const outputs = outputsIn(run.tests);
  let answers: Map<string, Answer[]> | undefined;
  return {
    meta,
    create(context) {
      answers ??= answersByCase(run);
      const { text } = context.sourceCode;
      const same =
        answers.get(keyOf(text, context.filename, context.options)) ??
        answers.get(keyOf(text, undefined, context.options));
      const answer = same !== undefined && same.length > 1 ? same.shift() : same?.[0];
      if (answer === undefined) {
        if (!outputs.has(text)) {
          throw new Error('The engine has no answer for this code, and no case has it as output.');
        }
        return {};
      }
      return {
        Program() {
          for (const row of answer.findings.filter((found) => isFinding(found, answer.tested))) {
            context.report(reportOf(row, run));
          }
        },
      };
    },
  };
}
