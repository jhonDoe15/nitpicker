import { clippyGroupOf } from './clippy-lints.mts';

type Labels = readonly string[];

const BUG: Labels = ['bug'];
const RELIABILITY: Labels = ['reliability'];
const MAINTAINABILITY: Labels = ['maintainability'];
const SIMPLIFICATION: Labels = ['simplification'];

const CLIPPY_GROUPS: ReadonlyMap<string, Labels> = new Map([
  ['correctness', BUG],
  ['suspicious', BUG],
  ['complexity', SIMPLIFICATION],
  ['perf', ['performance']],
  ['style', ['style']],
  ['pedantic', MAINTAINABILITY],
  ['restriction', MAINTAINABILITY],
  ['nursery', MAINTAINABILITY],
  ['cargo', MAINTAINABILITY],
]);

const CLIPPY_LINTS: ReadonlyMap<string, Labels> = new Map([
  ['unwrap_used', RELIABILITY],
  ['expect_used', RELIABILITY],
  ['let_underscore_must_use', RELIABILITY],
  ['mem_forget', RELIABILITY],
  ['todo', RELIABILITY],
]);

const RUSTC_LINTS: ReadonlyMap<string, Labels> = new Map([
  ['unused_must_use', RELIABILITY],
  ['unreachable_code', BUG],
  ['unused_variables', SIMPLIFICATION],
  ['unused_imports', SIMPLIFICATION],
  ['unused_mut', SIMPLIFICATION],
  ['dead_code', SIMPLIFICATION],
]);

/** Labels of a clippy or rustc lint finding, by the lint and else by its clippy group. */
export function rustLabels(tool: string, rule: string): Labels | undefined {
  if (tool === 'clippy') {
    return (
      CLIPPY_LINTS.get(rule) ?? CLIPPY_GROUPS.get(clippyGroupOf(rule) ?? '') ?? MAINTAINABILITY
    );
  }
  if (tool === 'rustc') {
    return RUSTC_LINTS.get(rule) ?? MAINTAINABILITY;
  }
  return undefined;
}
