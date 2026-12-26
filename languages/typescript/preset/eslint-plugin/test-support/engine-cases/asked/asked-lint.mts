import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { ESLint, Linter, Rule } from 'eslint';
import { replayEngineFindingsFrom } from '../../../../../../../shared/engine/engine-findings-file.mts';
import { fieldOf, fieldsOf, listOf } from '../../../../../../../shared/values/readers.mts';
import {
  isParseFailure,
  type EngineFinding,
} from '../../../../../../../shared/engine/engine-rows.mts';
import { writeReplay } from '../../../replay/replay-file.mts';
import { engineAnswers, findingsOf } from '../answers/engine-answers.mts';
import { engineCases } from '../answers/engine-case.mts';

type Config = Linter.Config | Linter.Config[];
type Source = { readonly code: string; readonly config: Config; readonly filename: string };
type Verifier = {
  verify(code: string, config: Config, options: { filename: string }): Linter.LintMessage[];
};
type Asked = {
  readonly options: Map<string, readonly unknown[]>;
  context: Rule.RuleContext | undefined;
};

type Question = {
  readonly code: string;
  readonly filename: string;
  readonly cwd: string;
  readonly options: Readonly<Record<string, readonly unknown[]>>;
  readonly languageOptions: Linter.LanguageOptions;
};

const OWN_PLUGIN = 'nitpicker';
const OWN_PREFIX = `${OWN_PLUGIN}/`;

function noted(name: string, { meta }: Rule.RuleModule, asked: Asked): Rule.RuleModule {
  return {
    ...(meta === undefined ? {} : { meta }),
    create(context) {
      asked.options.set(name, context.options);
      asked.context = context;
      return {};
    },
  };
}

function notedPlugin(plugin: ESLint.Plugin, asked: Asked): ESLint.Plugin {
  const rules = Object.entries(plugin.rules ?? {}).map(
    ([name, rule]): [string, Rule.RuleModule] => [name, noted(name, rule, asked)],
  );
  return { ...plugin, rules: Object.fromEntries(rules) };
}

function noting(config: Config, asked: Asked): Linter.Config[] {
  const plugins = new Map<ESLint.Plugin, ESLint.Plugin>();
  return [config].flat().map((entry) => {
    const own = entry.plugins?.[OWN_PLUGIN];
    if (own === undefined) {
      return entry;
    }
    const plugin = plugins.get(own) ?? notedPlugin(own, asked);
    plugins.set(own, plugin);
    return { ...entry, plugins: { ...entry.plugins, [OWN_PLUGIN]: plugin } };
  });
}

function findingsFor({ code, filename, cwd, options, languageOptions }: Question): EngineFinding[] {
  const cases = engineCases({ languageOptions }, { valid: [{ code, filename }], invalid: [] });
  const names = Object.keys(options);
  const answers = engineAnswers({ names, policy: {}, options, cwd }, cases);
  return answers.filter(({ findings }) => !findings.some(isParseFailure)).flatMap(findingsOf);
}

function rowOf(file: string, found: EngineFinding): unknown[] {
  const { rule, line, column, message, end, conditions, offered = [] } = found;
  return [file, rule, line, column, message, end?.line, end?.column, conditions, ...offered];
}

async function answered<Result>(
  question: Question,
  lint: () => Result | Promise<Result>,
): Promise<Result> {
  const stop = startReplay(question);
  try {
    return await lint();
  } finally {
    stop();
  }
}

function startReplay(question: Question): () => void {
  const file = path.relative(question.cwd, question.filename).replaceAll('\\', '/');
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-asked-lint-'));
  const replay = path.join(folder, 'replay.jsonl');
  writeReplay(replay, {
    file: [],
    ownFile: [file],
    rule: Object.keys(question.options).map((name) => OWN_PREFIX + name),
    typedFile: [],
    typedRule: [],
    finding: findingsFor(question).map((found) => rowOf(file, found)),
  });
  replayEngineFindingsFrom(replay);
  return () => {
    replayEngineFindingsFrom(undefined);
    rmSync(folder, { recursive: true, force: true });
  };
}

/** Lints as a run does: the engine is asked about our rules that are on for the file, and ESLint reports the answer. */
export function verifyOnEngine(linter: Verifier, source: Source): Linter.LintMessage[] {
  const { code, config, filename } = source;
  const asked: Asked = { options: new Map(), context: undefined };
  const others = linter.verify(code, noting(config, asked), { filename });
  const { context } = asked;
  if (context === undefined) {
    return others;
  }
  const stop = startReplay({
    code,
    filename: context.filename,
    cwd: context.cwd,
    options: Object.fromEntries(asked.options),
    languageOptions: context.languageOptions,
  });
  try {
    return linter.verify(code, config, { filename });
  } finally {
    stop();
  }
}

function ownOptions(rules: unknown): Question['options'] {
  return Object.fromEntries(
    Object.entries(fieldsOf(rules))
      .map(([ruleId, setting]) => ({ ruleId, setting: listOf(setting) }))
      .filter(({ ruleId, setting }) => ruleId.startsWith(OWN_PREFIX) && setting[0] !== 0)
      .map(({ ruleId, setting }) => [ruleId.slice(OWN_PREFIX.length), setting.slice(1)]),
  );
}

/** `verifyOnEngine` for an `ESLint` instance whose working directory is `cwd`. */
export async function lintTextOnEngine(
  eslint: ESLint,
  { cwd, code, filename }: { cwd: string; code: string; filename: string },
): Promise<Linter.LintMessage[]> {
  const config: unknown = await eslint.calculateConfigForFile(filename);
  const options = ownOptions(fieldOf(config, 'rules'));
  const languageOptions = fieldsOf(fieldOf(config, 'languageOptions'));
  const [result] = await answered({ code, filename, cwd, options, languageOptions }, () =>
    eslint.lintText(code, { filePath: filename }),
  );
  return result?.messages ?? [];
}
