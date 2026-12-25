import { withoutFixes } from '../../../../../../eslint-config/rule-hints.mts';
import { ruleModule } from '../../../../../test-support/rule-tester.mts';
import { rule as requireHttpTimeout } from '../../require-http-timeout.mts';

export const timeoutRule = withoutFixes(ruleModule(requireHttpTimeout));

type Missing = { readonly messageId: string; readonly data: { readonly call: string } };

export function missing(call: string): Missing[] {
  return [{ messageId: 'noTimeout', data: { call } }];
}
