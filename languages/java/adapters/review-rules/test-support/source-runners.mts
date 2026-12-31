import { reviewRows, type ReviewRow } from '../engine-rows/review-rows.mts';
import { PROJECT, useTempProjects } from './temp-projects.mts';

type Variant = { readonly file: string; readonly wrap: (body: string) => string };
type Runner<Result> = (body: string) => Result[];
type Runners<Result> = { readonly java: Runner<Result>; readonly kotlin: Runner<Result> };

export function sourceRunners<Result = unknown>(options: {
  readonly rule: string;
  readonly pick: (data: ReviewRow['data']) => Result;
  readonly java: Variant;
  readonly kotlin: Variant;
}): Runners<Result> {
  const projectWith = useTempProjects('nitpicker-review-source-');
  function runner({ file, wrap }: Variant, folder: string): Runner<Result> {
    return (body) => {
      const root = projectWith({ [`src/main/${folder}/${file}`]: wrap(body) });
      const rows = reviewRows(root, { projects: [PROJECT], kotlin: true }, [options.rule]);
      return rows.map(({ data }) => options.pick(data));
    };
  }
  return { java: runner(options.java, 'java'), kotlin: runner(options.kotlin, 'kotlin') };
}

export function wholeFileRunners(rule: string, className: string): Runners<unknown> {
  return sourceRunners({
    rule,
    pick: (data) => data['kind'],
    java: { file: `${className}.java`, wrap: (text) => text },
    kotlin: { file: `${className}.kt`, wrap: (text) => text },
  });
}
