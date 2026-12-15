import { NULL_FALL_THROUGH_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import { mainSourceTexts } from '../java-sources.mts';
import { parseSource } from '../max-value-sums/source/source-file.mts';
import { findFallThroughs } from './branches.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import type { MainSourceOptions } from '../java-sources.mts';
import { endingCalls } from '../../reporting/null-findings/ending-calls/ending-calls.mts';
import { textIndex } from '../../reporting/source-facts/source-index.mts';

function fallThroughMessage(name: string, kotlin: boolean, use?: string): string {
  const target = use === undefined ? 'code that uses' : `\`${use}\`, which uses`;
  const form = kotlin ? 'an `else`, `return` or `throw`' : '`return` (or an `else`)';
  return (
    `The null branch handles \`${name}\` and then falls through to ${target} \`${name}\`; ` +
    `add ${form} so the null case is handled once.`
  );
}

export function readNullFallThroughFindings(
  projectRoot: string,
  options: MainSourceOptions,
): ReviewFinding[] {
  const finding = findingFactory();
  const texts = mainSourceTexts(projectRoot, options);
  // A null branch that ends in a call which never returns (a Play render, a helper that always throws)
  // does not fall through. The index parses sources only once a candidate branch is asked about.
  const ending = endingCalls(
    textIndex(texts.filter(({ kotlin }) => !kotlin)),
    options.policy?.neverReturns ?? [],
  );
  return texts.flatMap(({ file, text, kotlin }) =>
    findFallThroughs(parseSource(text, { file, kotlin }))
      .filter(({ line, name }) => !ending.endsIfAt(file, line, name))
      .map(({ line, use, name, method }) =>
        finding({
          rule: NULL_FALL_THROUGH_RULE,
          file,
          line,
          symbol: name,
          key: `${file}:${method}:${name}`,
          message: fallThroughMessage(name, kotlin, use),
        }),
      ),
  );
}

export const NULL_FALL_THROUGH_ALLOWED = fallThroughMessage('<value>', false);
