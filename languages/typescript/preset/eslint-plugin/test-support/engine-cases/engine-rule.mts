import type { Linter, Rule } from 'eslint';
import type { EngineFinding } from '../../../../../../shared/engine/engine-rows.mts';
import { fieldsOf, listOf, type Fields } from '../../../../../../shared/values/readers.mts';
import { omitted } from '../../../../../../shared/config.mts';
import { nitpickerRules } from '../../index.mts';
import { offeredOf, offerOf, type Offered } from '../../replay/replay-fixes.mts';
import { engineAnswers, findingsOf, type Answer } from './answers/engine-answers.mts';
import { engineCases, type RuleTests } from './answers/engine-case.mts';
import { namedMessage } from './message-ids.mts';
import { outputsIn } from './offers.mts';

const NO_OFFERS: Offered = offeredOf(undefined, []);

export type EngineRun = {
  readonly name: string;
  readonly config: Linter.Config;
  readonly tests: RuleTests;
  readonly policy: Fields;
  readonly offers: boolean;
  readonly cwd?: string;
};

function keyOf(code: string, filename: string | undefined, options: readonly unknown[]): string {
  return JSON.stringify([code.replace(/^\uFEFF/u, ''), filename ?? '', options]);
}

function exceeds(
  { fix, suggest }: Offered,
  { fixable, hasSuggestions }: Rule.RuleMetaData,
): boolean {
  return (
    (fix !== undefined && fixable === undefined) || (suggest.length > 0 && hasSuggestions !== true)
  );
}

function reportOf(
  row: EngineFinding,
  { name, offers }: EngineRun,
  meta: Rule.RuleMetaData,
): Rule.ReportDescriptor {
  const start = { line: row.line, column: row.column - 1 };
  const loc =
    row.end === undefined
      ? start
      : { start, end: { line: row.end.line, column: row.end.column - 1 } };
  const named = namedMessage(meta.messages ?? {}, row.message);
  const [fix, suggest] = listOf(row.offered);
  const offered = offeredOf(fix, suggest);
  if (exceeds(offered, meta)) {
    throw new Error(`The engine offers a change that the rule ${name} does not announce.`);
  }
  return { ...(named ?? { message: row.message }), loc, ...offerOf(offers ? offered : NO_OFFERS) };
}

function answersByCase({
  name,
  config,
  tests,
  policy,
  cwd = process.cwd(),
}: EngineRun): Map<string, Answer[]> {
  const byCase = new Map<string, Answer[]>();
  for (const answer of engineAnswers({ names: [name], policy, cwd }, engineCases(config, tests))) {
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
  const meta = omitted(fieldsOf(nitpickerRules.rules[run.name]?.meta), ['defaultOptions']);
  const outputs = outputsIn(run.tests);
  let answers: Map<string, Answer[]> | undefined;
  return {
    meta: run.offers ? meta : omitted(meta, ['fixable', 'hasSuggestions']),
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
          for (const row of findingsOf(answer)) {
            context.report(reportOf(row, run, meta));
          }
        },
      };
    },
  };
}
