import path from 'node:path';
import { isStrictlyInside } from '../../../../../shared/filesystem.mts';
import type { MavenModule } from '../../typed/maven-values.mts';

export type Module = Pick<
  MavenModule,
  | 'basedir'
  | 'buildDirectory'
  | 'coordinates'
  | 'requires'
  | 'packaging'
  | 'kotlin'
  | 'sourceRoots'
  | 'testSourceRoots'
  | 'outputDirectory'
  | 'testOutputDirectory'
>;
export type BuiltRequest = {
  readonly checkout: string;
  readonly live: string;
  readonly reactor: readonly Module[];
};

export function demand(evidence: unknown): asserts evidence {
  if (!evidence) {
    throw new Error('the last compile does not prove these sources');
  }
}

export function liveOf({ checkout, live }: BuiltRequest, file: string): string {
  demand(file === checkout || isStrictlyInside(checkout, file));
  return path.join(live, path.relative(checkout, file));
}

export function classOf(source: string, roots: readonly string[]): string {
  const root = roots.find((candidate) => isStrictlyInside(candidate, source));
  demand(root !== undefined);
  return `${path.relative(root, source).slice(0, -'.java'.length)}.class`.split(path.sep).join('/');
}
