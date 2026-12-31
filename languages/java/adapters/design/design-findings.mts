import { readHeadPolicyFile } from '../../../../shared/head-policy.mts';
import { registeredFactRules } from '../../../../shared/project-rules/fact-rules.mts';
import { MODELLED_DESIGN_RULES } from '../../../../shared/project-rules/design/design-rules.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { type DesignModule, produceDesignFacts } from './producer/design-facts.mts';
import { fieldsOf, messageOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  type JavaEnvironment,
  type JavaFinding,
  type JavaPolicy,
  findingsOf,
} from '../typed/java-values.mts';
import type { EngineHooks } from '../../../../shared/engine/engine-run.mts';

type Evaluate = (facts: unknown, options: Readonly<Record<string, unknown>>) => unknown;
type DesignRequest = {
  readonly projectRoot: string;
  readonly listModules: () => readonly DesignModule[];
  readonly policy: JavaPolicy | undefined;
  readonly analyzerName?: string;
  readonly output?: string | undefined;
  readonly evaluate?: Evaluate;
  readonly environment?: JavaEnvironment | undefined;
  readonly engine?: EngineHooks | undefined;
};

export const DESIGN_FACTS_FAILURE_RULE = 'design-facts-failure';
export const DESIGN_FACTS_FILE = 'design-facts.json';

function toolError(analyzerName: string, error: unknown): JavaFinding {
  return {
    tool: analyzerName,
    rule: DESIGN_FACTS_FAILURE_RULE,
    path: '.',
    identity: DESIGN_FACTS_FAILURE_RULE,
    message: `The design rules could not read the Java sources: ${messageOf(error)}`,
    classification: 'tool-error',
  };
}

const MAX_NAMED_FILES = 5;
const NEEDS_EVERY_FILE: ReadonlySet<string> = new Set(['protocol-contract']);

function unreadError(analyzerName: string, unread: readonly string[]): JavaFinding[] {
  if (unread.length === 0) {
    return [];
  }
  const more = unread.length - MAX_NAMED_FILES;
  const rest = more > 0 ? ` and ${String(more)} more` : '';
  const named = `${unread.slice(0, MAX_NAMED_FILES).join(', ')}${rest}`;
  const skipped = [...NEEDS_EVERY_FILE].join(', ');
  const message = `these files were left out: ${named}; ${skipped} was skipped, as it needs every file`;
  return [toolError(analyzerName, new Error(message))];
}

export function designPolicy(
  policy: JavaPolicy = {},
  headPolicy: unknown,
): Readonly<Record<string, unknown>> {
  const head = fieldsOf(headPolicy);
  const protocols = policy['protocols'] ?? head['protocols'];
  return {
    ...head,
    ...(protocols === undefined ? {} : { protocols }),
    exceptions: policy.exceptions ?? head['exceptions'] ?? [],
  };
}

export function designFindings({
  projectRoot,
  listModules,
  policy,
  analyzerName = 'java',
  output,
  evaluate = sharedFactFindings,
  environment,
  engine,
}: DesignRequest): JavaFinding[] {
  if (analyzerName !== 'java') {
    return [];
  }
  try {
    const facts = produceDesignFacts({
      projectRoot,
      modules: listModules(),
      output,
      environment,
      engine,
    });
    const found = findingsOf(
      evaluate(facts, {
        language: 'java',
        analyzerName,
        policy: designPolicy(policy, readHeadPolicyFile(environment ?? {})),
        rules: MODELLED_DESIGN_RULES.filter((rule) => registeredFactRules('java').includes(rule)),
      }),
    );
    const unread = textsOf(facts['unread']);
    return [
      ...found.filter((finding) => unread.length === 0 || !NEEDS_EVERY_FILE.has(finding.rule)),
      ...unreadError(analyzerName, unread),
    ];
  } catch (error) {
    return [toolError(analyzerName, error)];
  }
}
