import { ruleMessages } from '../../../test-support/engine-cases/asked/asked-rule.mts';

function escaped(text: string): string {
  return text.replaceAll(/[.*+?^${}()|[\]\\]/gu, (special) => `\\${special}`);
}

const messages = ruleMessages('no-uncoerced-request-input');

export function expectedError(
  messageId: string,
  data: Record<string, string> = {},
): { message: RegExp } {
  const template = String(messages[messageId]);
  const parts = template.split(/(\{\{\w+\}\})/u).map((part: string) => {
    const name = /^\{\{(\w+)\}\}$/u.exec(part)?.[1];
    if (name === undefined) {
      return escaped(part);
    }
    return Object.hasOwn(data, name) ? escaped(String(data[name])) : '.+';
  });
  return { message: new RegExp(['^', ...parts, '$'].join(''), 'u') };
}
