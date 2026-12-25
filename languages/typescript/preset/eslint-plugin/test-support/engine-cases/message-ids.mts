import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';

export type Named = { readonly messageId: string; readonly data: Record<string, string> };

const PLACEHOLDER = /\{\{([^{}]+)\}\}/u;
const PLACEHOLDERS = /\{\{[^{}]+\}\}/gu;

function patternOf(template: string): { pattern: RegExp; names: string[] } {
  const parts = template
    .split(PLACEHOLDER)
    .map((part, index) => (index % 2 === 0 ? part : part.trim()));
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

function writtenLength(template: string): number {
  return template.replaceAll(PLACEHOLDERS, '').length;
}

export function namedMessage(
  messages: Readonly<Record<string, string>>,
  message: string,
): Named | undefined {
  const mostWritten = Object.entries(messages).sort(
    ([, left], [, right]) => writtenLength(right) - writtenLength(left),
  );
  for (const [messageId, template] of mostWritten) {
    const { pattern, names } = patternOf(template);
    const values = pattern.exec(message)?.slice(1);
    if (values !== undefined) {
      const data = names.map((name, index): [string, string] => [name, values[index] ?? '']);
      return { messageId, data: Object.fromEntries(data) };
    }
  }
  return undefined;
}
