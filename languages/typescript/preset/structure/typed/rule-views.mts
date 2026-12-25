import { rootPattern } from '../../layout/source-root/root-paths.mts';

export function rootExpression(roots: readonly string[]): RegExp {
  return new RegExp(rootPattern(roots));
}
