import { describeRuleFinding } from '../rule-hints.mts';
import type { HintData } from '../hints/hint-types.mts';
import { exceptionRoute } from '../../../../shared/exceptions/rule-names.mts';

export type SampleSpec = {
  readonly tool: string;
  readonly rule: string;
  readonly data?: HintData | undefined;
  readonly subject?: string | undefined;
};
export type Sample = {
  tool: string;
  rule: string;
  subject: string | undefined;
  path: string;
  identity: string;
  message: string;
  classification: string;
};

export function route(rule: string, path = 'src/a.py'): string {
  return String(exceptionRoute({ rule, path, key: 'python.exceptions' }));
}

export function sample({ tool, rule, data, subject }: SampleSpec): Sample {
  return {
    tool,
    rule,
    subject,
    path: 'src/a.py',
    identity: 'x',
    message:
      data === undefined ? 'The base message.' : describeRuleFinding(rule, 'total.rate', { data }),
    classification: 'enforceable',
  };
}
