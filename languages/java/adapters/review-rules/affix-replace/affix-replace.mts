import { textOf } from '../../../../../shared/values/readers.mts';
import { AFFIX_REPLACE_RULE } from '../../../catalog/rules/review-rule-names.mts';
import type { MinedRule } from '../review-types.mts';

export const AFFIX_REPLACE_EXCEPTION_RULE = `pmd/${AFFIX_REPLACE_RULE}`;

const SUFFIX = 'suffix';

function messageFor(kind: string, kotlin: boolean): string {
  const part = kind === SUFFIX ? SUFFIX : 'prefix';
  const fix = kotlin
    ? '`removeSuffix(".git")` or `removePrefix(root)`'
    : '`endsWith` and `substring`, or `startsWith` and `substring` for a prefix';
  const where = kind === SUFFIX ? 'end' : 'start';
  return (
    `\`replace\` removes the ${part} anywhere in the text, not only at the ${where} ` +
    `(\`blog.git.io\` loses its \`.git\`). Remove it with an anchored check: ${fix}.`
  );
}

export const affixReplaceRule: MinedRule = {
  id: AFFIX_REPLACE_RULE,
  message: (data, kotlin) => messageFor(textOf(data['kind']), kotlin),
};

export const AFFIX_REPLACE_ALLOWED = messageFor(SUFFIX, false);
