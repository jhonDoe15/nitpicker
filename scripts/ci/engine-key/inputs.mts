import { readFileSync } from 'node:fs';
import path from 'node:path';
import { parse } from 'yaml';
import { fieldAt, requiredText } from '../../json/fields.mts';

export function engineInputPatterns(root: string): string[] {
  const action: unknown = parse(
    readFileSync(path.join(root, '.github/actions/engine/key/action.yml'), 'utf8'),
  );
  const expression = requiredText(
    fieldAt(action, 'runs', 'steps', 0, 'env', 'SOURCES'),
    'the engine cache input patterns',
  );
  const patterns = [...expression.matchAll(/'([^']+)'/gu)].map(([, pattern = '']) => pattern);
  if (patterns.length === 0) {
    throw new Error('The engine cache input patterns are empty');
  }
  return patterns;
}
