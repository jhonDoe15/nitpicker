import { withHint } from '../../../typed/rule-hint-views.mts';
import type { LibrariesInput } from '../../../typed/rule-hint-views.mts';

export function allowedForm(rule: string, subject: string, libraries?: LibrariesInput): unknown {
  const finding = {
    tool: 'python-rules',
    rule,
    subject,
    path: 'src/a.py',
    message: 'Found.',
    classification: 'enforceable',
  };
  return withHint(finding, libraries)['allowedForm'];
}
