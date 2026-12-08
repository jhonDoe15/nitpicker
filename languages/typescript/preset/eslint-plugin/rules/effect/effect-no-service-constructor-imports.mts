import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { EFFECT_DOCS, projectLibraries, whenEffect, type EffectRule } from './effect-project.mts';
import { moduleText, providesLayerFor } from './service-modules.mts';
import type { LibraryChoices } from '../typed/policy-views.mts';

type MessageId = 'serviceConstructorImport';

const CONSTRUCTOR = /^make([A-Z]\w*)$/u;
const TEST_FILE = /\.(?:test|spec)\.[cm]?[jt]sx?$/u;

function importedName(specifier: TSESTree.ImportClause): string | undefined {
  const isValue =
    specifier.type === AST_NODE_TYPES.ImportSpecifier && specifier.importKind !== 'type';
  return isValue && specifier.imported.type === AST_NODE_TYPES.Identifier
    ? specifier.imported.name
    : undefined;
}

export function effectNoServiceConstructorImportsRule(
  libraries: LibraryChoices,
): EffectRule<MessageId> {
  return {
    meta: {
      type: 'suggestion',
      docs: {
        ...EFFECT_DOCS,
        description:
          'Get an Effect service from its Layer instead of importing its make constructor',
      },
      schema: [],
      messages: {
        serviceConstructorImport:
          '`{{name}}` builds the `{{capability}}` service that `{{source}}` also provides as a Layer; calling it directly skips the dependency wiring. Provide the Layer and `yield* {{capability}}` where it is used. Tests may call the constructor.',
      },
    },
    create: (context) => {
      if (TEST_FILE.test(context.filename)) {
        return {};
      }
      return whenEffect(context, libraries, () => ({
        ImportDeclaration(node) {
          const source = node.source.value;
          if (!source.startsWith('.') || node.importKind === 'type') {
            return;
          }
          const text = moduleText(context.filename, source);
          for (const specifier of node.specifiers) {
            const name = importedName(specifier);
            const capability = name === undefined ? undefined : CONSTRUCTOR.exec(name)?.[1];
            if (
              capability !== undefined &&
              text !== undefined &&
              providesLayerFor(text, capability)
            ) {
              context.report({
                node: specifier,
                messageId: 'serviceConstructorImport',
                data: { name, capability, source },
              });
            }
          }
        },
      }));
    },
  };
}

export const rule = effectNoServiceConstructorImportsRule(projectLibraries());
