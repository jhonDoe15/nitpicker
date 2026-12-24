import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import { typeServices } from '../security/security-values.mts';
import {
  dataListener,
  hasEncodingEvidence,
  isAny,
  isBinaryChunk,
  isStreamReceiver,
  streamLoop,
  typeNames,
  yieldsStrings,
  type Chunk,
  type Services,
} from './chunk-sources.mts';
import { usesOf, type Use } from './chunk-uses.mts';

type MessageId = 'collected' | 'decoded' | 'matched';

function reportData(use: Use): Record<string, string> {
  if (use.kind === 'collected') {
    return { target: use.target };
  }
  return use.kind === 'matched' ? { method: use.method } : {};
}

function judged(
  context: Readonly<TSESLint.RuleContext<MessageId, []>>,
  services: Services,
  chunk: Chunk,
): boolean {
  const { sourceCode } = context;
  const receiver = sourceCode.getText(chunk.receiver);
  if (
    sourceCode.text.includes(`${receiver}.setEncoding(`) ||
    yieldsStrings(sourceCode, chunk.receiver)
  ) {
    return false;
  }
  const typed = chunk.outer === undefined ? chunk.variable.identifiers.slice(0, 1) : [chunk.outer];
  return typed.some((identifier) => {
    if (isBinaryChunk(services, identifier)) {
      return true;
    }
    return (
      isAny(services, identifier) &&
      isStreamReceiver(services, chunk) &&
      !hasEncodingEvidence(sourceCode.text)
    );
  });
}

export const rule: TSESLint.RuleModule<MessageId, [], { readonly requiresTypeChecking: boolean }> =
  {
    meta: {
      type: 'problem',
      docs: {
        description: 'Report stream chunks that are decoded or matched one at a time',
        requiresTypeChecking: true,
      },
      schema: [],
      messages: {
        collected:
          '`{{target}}` collects stream chunks as text one at a time, so a multibyte character split across two chunks is corrupted. Keep the chunks (`parts.push(chunk)`) and decode once at the end (`Buffer.concat(parts).toString("utf8")`), or call `setEncoding("utf8")` on the stream first.',
        decoded:
          'This `decode` call decodes one chunk on its own, so a multibyte character split across two chunks is corrupted. Pass `{ stream: true }` as the second argument for every chunk and call `decode()` once more at the end, or collect the chunks and decode them together.',
        matched:
          '`{{method}}` looks for text inside a single chunk, so a match split across two chunks is missed. Search the new chunk together with the end of the one before (a rolling tail of the length of the match), and keep the parts in a list to join them once.',
      },
    },
    create(context) {
      const services = typeServices(context);
      if (services === undefined) {
        return {};
      }
      const { sourceCode } = context;
      const resolved: Services = {
        checker: services.program.getTypeChecker(),
        toTs: (node) => services.esTreeNodeToTSNodeMap.get(node),
      };
      function check(chunk: Chunk | undefined) {
        if (chunk === undefined || !judged(context, resolved, chunk)) {
          return;
        }
        function isDecoder(receiver: TSESTree.Node): boolean {
          return typeNames(resolved, receiver).includes('TextDecoder');
        }
        for (const use of usesOf(sourceCode, chunk, isDecoder)) {
          context.report({ node: use.node, messageId: use.kind, data: reportData(use) });
        }
      }
      return {
        CallExpression(node) {
          check(dataListener(sourceCode, node));
        },
        ForOfStatement(node) {
          check(streamLoop(sourceCode, node));
        },
      };
    },
  };
