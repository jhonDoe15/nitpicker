import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';

export type Named = { readonly messageId: string; readonly data: Record<string, string> };

const PLACEHOLDER = /\{\{\s*([^{}]+?)\s*\}\}/u;
const PLACEHOLDERS = /\{\{[^{}]+\}\}/gu;

function patternOf(template: string): { pattern: RegExp; names: string[] } {
  const parts = template.split(PLACEHOLDER);
  const names = parts.filter((_, index) => index % 2 === 1);
  const seen = new Set<string>();
  const pattern = parts.map((part, index) => {
    if (index % 2 === 0) {
      return escapeRegExp(part);
    }
    const again = seen.has(part);
    seen.add(part);
    return again ? `\\${String([...seen].indexOf(part) + 1)}` : '([^]*)';
  });
  return { pattern: new RegExp(`^${pattern.join('')}$`, 'u'), names: [...new Set(names)] };
}

export function namedMessage(
  messages: Readonly<Record<string, string>>,
  message: string,
): Named | undefined {
  const written = ([, template]: [string, string]) => template.replaceAll(PLACEHOLDERS, '').length;
  const mostWritten = Object.entries(messages).sort(
    (left, right) => written(right) - written(left),
  );
  for (const [messageId, template] of mostWritten) {
    const { pattern, names } = patternOf(template);
    const values = pattern.exec(message)?.slice(1);
    if (values !== undefined) {
      const data = names.map((name, index) => [name, values[index] ?? '']);
      return { messageId, data: Object.fromEntries(data) as Record<string, string> };
    }
  }
  return undefined;
}
