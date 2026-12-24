export const STABLE_NAME = /cache_?key|shard|partition|bucket|dedup|stable_?id/i;
const SECRET_WORD = new RegExp(
  [
    'pass|pwd|^pw|pw$|^pin|pin$|pin.?code|hmac|encrypt|master.?key|secret|token|credential',
    'api_?key|private_?key|salt|signature|session|nonce|otp|authori|authentic',
  ].join('|'),
  'i',
);
export const WORD = /[A-Za-z_]\w*/g;

export function namesSecret(words: readonly string[]): boolean {
  return words.some((word) => SECRET_WORD.test(word));
}
