import { textOf } from '../../values/readers.mts';
const ROUTE =
  /\s*If this is intended, add (\{.*\}) to "(?:python\.)?exceptions" in nitpicker\.config\.json\.$/su;

function requireJsonRoute(text: string): void {
  try {
    JSON.parse(text);
  } catch (error) {
    throw new Error('The exception route of a finding message is not valid JSON', { cause: error });
  }
}

export function adviceOf(message: string): string {
  const match = ROUTE.exec(message);
  if (match === null) {
    return message;
  }
  requireJsonRoute(textOf(match[1]));
  return message.slice(0, match.index).trim();
}
