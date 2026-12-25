import { withHint } from '../../../rule-hints.mts';
import type { Libraries } from '../../../libraries/typed/library-types.mts';

export function allowedForm(rule: string, subject: string, libraries?: Libraries): unknown {
  const finding = {
    tool: 'python-rules',
    rule,
    subject,
    path: 'src/a.py',
    identity: 'x',
    message: 'Found.',
    classification: 'enforceable',
  };
  return withHint(finding, libraries)['allowedForm'];
}
