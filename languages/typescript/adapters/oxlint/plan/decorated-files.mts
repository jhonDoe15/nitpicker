import { readFileSync } from 'node:fs';
import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import {
  parseProgram,
  withParents,
} from '../../../conventions/measures/parsing/estree-program.mts';

const DECORATOR = /(?:^|[\s(,])@[A-Za-z_$]/mu;

export function hasDecoratorNode(absoluteFile: string): boolean {
  const text = readFileSync(absoluteFile, 'utf8');
  if (!DECORATOR.test(text)) {
    return false;
  }
  const parsed = parseProgram(text, absoluteFile);
  return (
    parsed.ast === undefined ||
    withParents(parsed).some((node) => node.type === AST_NODE_TYPES.Decorator)
  );
}
