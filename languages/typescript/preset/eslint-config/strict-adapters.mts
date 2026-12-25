import path from 'node:path';
import { linterConfigs } from './typed/config-types.mts';
import { controlFlowTypedRules } from './strict/strict-control-flow.mts';
import { codeExtensions } from '../layout.mts';
import { tseslint } from './registry/policy-plugins.mts';

export function adapterGlobsFor(sourceRoots: readonly string[]): string[] {
  return sourceRoots.map((root: string) =>
    path.posix.join(root, `main/features/*/adapters/**/*.${codeExtensions}`),
  );
}

const adapterGlobs = adapterGlobsFor(['src']);

const throwMessage =
  'Throw an Error subclass that preserves cause (new DomainError(message, { cause })), not a bare Error or a non-error value.';

export const restrictedAdapterSyntax = [
  {
    selector:
      'ThrowStatement > :matches(Literal, TemplateLiteral, ObjectExpression, ArrayExpression)',
    message: throwMessage,
  },
  {
    selector: "ThrowStatement > NewExpression[callee.name='Error']",
    message: throwMessage,
  },
];

export const strictAdaptersTypedConfig = linterConfigs([
  {
    files: adapterGlobs,
    plugins: { '@typescript-eslint': tseslint.plugin },
    rules: {
      ...controlFlowTypedRules,
      '@typescript-eslint/only-throw-error': 'error',
    },
  },
]);
