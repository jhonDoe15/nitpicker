import { reviewRows, type ReviewRow } from '../engine-rows/review-rows.mts';
import { PROJECT, useTempProjects } from './temp-projects.mts';

type Options = { readonly kotlin: boolean };
type Runner<Result> = (body: string, variant?: Options) => Result[];

export function checkRunner<Result>(options: {
  readonly rule: string;
  readonly pick: (row: ReviewRow) => Result;
}): Runner<Result> {
  const projectWith = useTempProjects('nitpicker-review-check-');
  return function run(body, { kotlin } = { kotlin: false }) {
    const file = kotlin ? 'src/main/kotlin/A.kt' : 'src/main/java/A.java';
    const root = projectWith({ [file]: `class A {\n${body}\n}\n` });
    return reviewRows(root, { projects: [PROJECT], kotlin }, [options.rule]).map(options.pick);
  };
}

export function namesOf(rule: string): Runner<unknown> {
  return checkRunner({ rule, pick: ({ data }) => data['name'] });
}

export function linesOf(rule: string): Runner<number> {
  return checkRunner({ rule, pick: ({ line }) => line });
}
