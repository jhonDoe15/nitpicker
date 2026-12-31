import { type CliSettings, type Options, fields } from './cli-steps.mts';
import { type Cruiser, call } from './cruiser-source.mts';

/**
 * How dependency-cruiser resolves names for one graph, without what it kept of the graph before: its caches and the
 * list of extensions it follows, which it otherwise takes from the first name it resolves in a process.
 */
export async function freshResolving(
  { resolveOptions, transpileOptions }: CliSettings,
  options: Options,
  cruiser: Cruiser,
): Promise<unknown> {
  const [clearCaches, normalize, isFollowable] = await Promise.all([
    cruiser.exported('extract/clear-caches.mjs'),
    cruiser.exported('main/resolve-options/normalize.mjs'),
    cruiser.exported('extract/resolve/module-classifiers.mjs', 'isFollowable'),
  ]);
  const resolving = await call(normalize, [resolveOptions, options, transpileOptions.tsConfig]);
  call(clearCaches, []);
  call(isFollowable, ['', { ...fields(resolving), bustTheCache: true }]);
  return resolving;
}
