import { readFileSync } from 'node:fs';
import { numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { type ReviewRow, reviewRows } from '../engine-rows/review-rows.mts';
import { type MainSourceOptions, pathInside, projectSourceFiles } from '../java-sources.mts';
import type { SourceProject } from '../review-types.mts';
import { SPRING_CONTEXT_RULE } from '../../../catalog/rules/review-rule-names.mts';

const APPLICATION = /@SpringBootApplication\b/u;

function springContextMessage({
  contexts,
  sharing,
  alike = 0,
  example,
  mocks,
}: {
  contexts: number;
  sharing: number;
  alike?: number;
  example: string;
  mocks: string;
}): string {
  const own = mocks === '' ? 'no mock beans' : `the mock beans ${mocks}`;
  const starts =
    alike === 0
      ? 'This test class starts its own application context.'
      : `This test class and ${String(alike)} more with the same mock beans start an application context of their own.`;
  return `${starts} Its configuration is the same as that of ${String(sharing)} other test classes of the module (${example} is one) except for its mock beans (${own}), and every distinct set of @MockBean, @MockitoBean, @SpyBean and @MockitoSpyBean fields is a separate entry in Spring's context cache, so these classes start ${String(contexts)} contexts between them. Declare the mocks in a base class or @TestConfiguration that all of them share, or test this class without the whole context: a slice such as @WebMvcTest or a unit test that creates the class with new.`;
}

export const SPRING_CONTEXT_ALLOWED = springContextMessage({
  contexts: 3,
  sharing: 4,
  example: '<TestClass>',
  mocks: '@MockBean <Type>',
});

function severalApplications(projectRoot: string, project: SourceProject): boolean {
  const applications = [
    ...projectSourceFiles(projectRoot, { projects: [project], kotlin: false, test: false }).keys(),
  ].filter((file) => APPLICATION.test(readFileSync(pathInside(projectRoot, file), 'utf8')));
  return applications.length > 1;
}

function fittingRows(
  projectRoot: string,
  projects: readonly SourceProject[],
  rows: readonly ReviewRow[],
): readonly ReviewRow[] {
  const byModule = Map.groupBy(rows, ({ data }) => numberOr(data['module'], -1));
  return [...byModule].flatMap(([module, found]) => {
    const project = projects[module];
    if (project === undefined) {
      throw new Error(`The engine named module ${String(module)}, which this build does not have.`);
    }
    if (found.every(({ data }) => data['applications'] === 'any')) {
      return found;
    }
    const wanted = severalApplications(projectRoot, project) ? 'several' : 'one';
    return found.filter(({ data }) => data['applications'] === wanted);
  });
}

export function readSpringContextFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [SPRING_CONTEXT_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  const found = rows.filter(({ rule }) => rule === SPRING_CONTEXT_RULE);
  return fittingRows(projectRoot, options.projects, found).map(({ rule, file, line, data }) => {
    const name = textOf(data['name']);
    return {
      ...finding({
        rule,
        file,
        line,
        symbol: name,
        key: name,
        message: springContextMessage({
          contexts: numberOr(data['contexts'], 0),
          sharing: numberOr(data['sharing'], 0),
          alike: numberOr(data['alike'], 0),
          example: textOf(data['example']),
          mocks: textOf(data['mocks']),
        }),
      }),
      classification: 'descriptive',
    };
  });
}
