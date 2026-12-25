import { resolveModuleSpecifier } from '../../../modules/module-resolution.mts';

export type ConstantValue =
  | { readonly kind: 'string'; readonly value: string }
  | { readonly kind: 'number'; readonly value: number };

export function resolvedFile(written: string, containingFile: string): string | undefined {
  const target = resolveModuleSpecifier(written, containingFile);
  return target.kind === 'file' ? target.path : undefined;
}
