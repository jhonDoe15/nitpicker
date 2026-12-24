import { behaviourAnswer } from '../../../../../../shared/library-behaviours/library-behaviours.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { javaRelease } from '../../../../builds/rulesets/pmd-rulesets.mts';
import { reportedCompiler } from '../../../../builds/typed/lint-plan.mts';

const CHARSET_RULES = new Set(['DefaultCharset', 'DM_DEFAULT_ENCODING']);

function defaultCharsetVaries(compiler: unknown): boolean {
  const release =
    compiler === undefined ? undefined : `${String(javaRelease(reportedCompiler(compiler)))}.0.0`;
  return behaviourAnswer('jdk/default-charset-varies', release) === 'holds';
}

export function withoutSettledCharset<Finding>(
  findings: readonly Finding[],
  compiler: unknown,
): readonly Finding[] {
  return defaultCharsetVaries(compiler)
    ? findings
    : findings.filter((finding) => !CHARSET_RULES.has(String(fieldOf(finding, 'rule'))));
}
