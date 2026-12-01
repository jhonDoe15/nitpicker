import { dynamicImports } from '../graph/import-graph.mts';
import { matchesPaths } from '../graph/paths.mts';
import type { Options } from './areas.mts';
import { type Model, ancestors, createModel } from './model.mts';

export type ComputedImportAudit = {
  readonly unlisted: readonly string[];
  readonly stale: readonly string[];
};

type FoundCall = { readonly file: string; readonly line: number; readonly call: string };

function foundCalls(model: Model): FoundCall[] {
  return [...model.graph.keys()]
    .filter((file) => model.files.has(file))
    .flatMap((file) =>
      dynamicImports(model.read(file), file).computed.map(({ line, call }) => ({
        file,
        line,
        call,
      })),
    );
}

/**
 * The computed imports of the scanned files that the review does not list, as `file:line call`,
 * and the listed calls that no longer occur, as `file call`, in a model of the checkout.
 */
export function unreviewedIn(model: Model): ComputedImportAudit {
  const reviews = model.areas.computedImports ?? [];
  const found = foundCalls(model);
  const unlisted = found
    .filter(
      ({ file, call }) =>
        !reviews.some((review) => review.file === file && review.calls.includes(call)),
    )
    .map(({ file, line, call }) => `${file}:${String(line)} ${call}`);
  const stale = reviews.flatMap((review) =>
    review.calls
      .filter((call) => !found.some((entry) => entry.file === review.file && entry.call === call))
      .map((call) => `${review.file} ${call}`),
  );
  return { unlisted, stale };
}

export function unreviewedComputedImports(
  repoFiles: readonly string[],
  options: Options = {},
): ComputedImportAudit {
  return unreviewedIn(createModel(repoFiles, options));
}

/** The files that no test, rule or run-everything entry accounts for, in a model of the checkout. */
export function unaccountedIn(model: Model): string[] {
  return model.repoFiles.filter(
    (file) =>
      !(
        model.index.has(file) ||
        ancestors(file).some((dir) => model.index.has(dir)) ||
        model.runAllFiles.has(file) ||
        matchesPaths(file, model.areas.runAll) ||
        model.areas.rules.some((rule) => matchesPaths(file, rule.paths))
      ),
  );
}

export function unaccountedFiles(repoFiles: readonly string[], options: Options = {}): string[] {
  return unaccountedIn(createModel(repoFiles, options));
}
