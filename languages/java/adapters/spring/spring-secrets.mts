import { LOWER_TO_UPPER_CASE } from '../../../../shared/patterns/text-patterns.mts';

const SECRET_WORDS = new Set([
  'password',
  'passwd',
  'passphrase',
  'secret',
  'token',
  'credential',
  'credentials',
  'apikey',
  'privatekey',
  'secretkey',
  'accesskey',
  'signingkey',
  'encryptionkey',
  'hmackey',
  'jwtkey',
  'cryptokey',
  'masterkey',
]);
const KEY_OWNER_WORDS = new Set([
  'api',
  'jwt',
  'encryption',
  'signing',
  'hmac',
  'crypto',
  'master',
  'access',
  'secret',
  'private',
]);
const PLACEHOLDER = /^\$\{[^}:]*(?::(.*))?\}$/;
const DEFAULTED = /\$\{[^${}:]*:((?:[^{}]|\$\{[^${}:]*\})*)\}/g;
const ENUM_WORD = /^[a-z]+(?:[-_][a-z]+)*$/;
const NOT_LITERAL = [
  /^(?:null|~)$/i,
  /^(?:true|false|on|off|yes|no)$/i,
  /^[+-]?\d+(?:\.\d+)?$/,
  /^\*[\w-]+$/,
  /^@[^@\s]+@$/,
  /^ENC\(.*\)$/,
  /^\{(?:cipher|bcrypt|pbkdf2|scrypt|argon2|sha256)\}/,
  /^#\{/,
  /^(?:classpath\*?|file):/i,
];
const URL_PASSWORD = /:\/\/[^/\s:@]*:([^@\s/]+)@/;
const URL_PARAMETER =
  /[?&;][\w.-]*(?:password|pwd|passwd|secret|token|api[-_]?key|access[-_]?key)=([^&;\s]+)/i;
const URL_KEY_PARAMETER = /[?&;]key=([\w-]{20,})(?:[&;\s]|$)/;
const ORACLE_LOGIN = /^jdbc:oracle:\w+:@?[^/@\s:]+\/([^@\s]+)@/i;
const URL_TEMPLATE = /^(?:\{[^}]*\}|%[a-z]|<[^>]*>)$/i;
const ALGORITHM = /^(?:[A-Z]{2,6}\d{0,4}|[A-Z]+(?:_[A-Z]+)+)$/;

function keyWords(key: string): string[] {
  const segments = key.split('.');
  const words = segmentWords(String(segments.pop()));
  if (words.length === 1 && words[0] === 'key' && segments.length > 0) {
    const owner = segmentWords(String(segments.at(-1))).at(-1) ?? '';
    return KEY_OWNER_WORDS.has(owner) ? [owner, 'key'] : words;
  }
  return words;
}

function segmentWords(segment: string): string[] {
  return segment
    .replaceAll(/\[\d+\]/g, '')
    .replaceAll(LOWER_TO_UPPER_CASE, '$1-$2')
    .replaceAll(/([A-Z])([A-Z][a-z])/g, '$1-$2')
    .toLowerCase()
    .split(/[-_]+/)
    .filter((word) => word !== '');
}

const COMPOUND_WORDS = 2;

function endsWithSecretWord(words: readonly string[]): boolean {
  return (
    SECRET_WORDS.has(words.at(-1) ?? '') || SECRET_WORDS.has(words.slice(-COMPOUND_WORDS).join(''))
  );
}

export function isSecretKey(key: string): boolean {
  return endsWithSecretWord(keyWords(key));
}

export function placeholderDefault(value: string): string {
  const pending = [value];
  for (const text of pending) {
    const placeholder = PLACEHOLDER.exec(text);
    if (placeholder !== null) {
      pending.push(placeholder[1] ?? '');
    }
  }
  return String(pending.at(-1));
}

export function resolveDefaults(value: string): string {
  const pending = [value];
  for (const text of pending) {
    const next = text.replaceAll(DEFAULTED, '$1');
    if (next !== text) {
      pending.push(next);
    }
  }
  return String(pending.at(-1));
}

function isLiteralValue(value: string, isLabel: boolean): boolean {
  const text = placeholderDefault(value);
  if (text === '' || text.startsWith('${') || NOT_LITERAL.some((pattern) => pattern.test(text))) {
    return false;
  }
  return !(isLabel && (ENUM_WORD.test(text) || ALGORITHM.test(text)));
}

export function isLiteralSecret(key: string, value: string): boolean {
  const words = keyWords(key);
  const ownerKey = segmentWords(key.replace(/^.*\./su, '')).join('-') === 'key';
  return (
    endsWithSecretWord(words) && isLiteralValue(value.trim(), ownerKey || words.at(-1) === 'token')
  );
}

export function secretVariable(key: string): string {
  return key
    .replaceAll(/\[\d+\]/g, '')
    .replaceAll('-', '')
    .replaceAll('.', '_')
    .toUpperCase();
}

export function credentialUrl(value: string): boolean {
  const text = placeholderDefault(value.trim());
  return [URL_PASSWORD, URL_PARAMETER, URL_KEY_PARAMETER, ORACLE_LOGIN].some((pattern) => {
    const secret = pattern.exec(text)?.[1];
    return secret !== undefined && !secret.startsWith('${') && !URL_TEMPLATE.test(secret);
  });
}
