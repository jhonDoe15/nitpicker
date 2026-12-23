import {
  WEAK_HASH,
  TLS_VERIFICATION_OFF,
} from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { escapeRegExp } from '../typed/typed-scan.mts';
import { closingIndex } from '../kotlin-brackets.mts';
import { inImport, literalAt, splitArguments } from '../kotlin-source.mts';
import type { Ruled, Scanned } from '../typed/scan-shapes.mts';
import type { Reported, Span } from '../typed/rule-shapes.mts';

const ALGORITHM_CALL =
  /\b(MessageDigest|Mac|Signature|KeyGenerator)\s*\.\s*getInstance\s*\(|\bDigestUtils\s*\(/g;
const WEAK_ALGORITHMS: Readonly<Record<string, RegExp>> = {
  MessageDigest: /^(?:MD[245]|SHA-?1?)$/i,
  DigestUtils: /^(?:MD[245]|SHA-?1?)$/i,
  Mac: /^HmacMD5$/i,
  KeyGenerator: /^HmacMD5$/i,
  Signature: /^(?:MD[25]|SHA1?)with/i,
};
const FUNCTION_HEAD = /\bfun\s+(?:<[^>]*>\s*)?(?:[\w<>?]+\.)?(\w+)\s*\(/g;
const STABLE_KEY = /cache_?key|shard|partition|bucket|dedup|stable_?id/i;
const NAME_BASED_UUID = /\bnameUUIDFromBytes\s*\([^\n]*(?:\.digest|md5|sha1)\b/i;
const SECRET_WORD =
  /passw|pwd|secret|token|credential|api_?key|private_?key|salt|signature|session|nonce|otp|authori|authentic/i;
const ALGORITHM_CONSTANT =
  /^(?:MessageDigestAlgorithms|HmacAlgorithms)\s*\.\s*(MD[245]|SHA_1|HMAC_MD5)$/;
const CODEC_HELPERS =
  'md[25](?:Hex)?|sha1?(?:Hex)?|get(?:Md[25]|Sha1?)Digest|md5Digest(?:AsHex)?|appendMd5DigestAsHex';
const WEAK_HELPER = new RegExp(
  [
    String.raw`\b(?:DigestUtils\s*\.\s*(?:${CODEC_HELPERS})|Hashing\s*\.\s*(?:md5|sha1)`,
    String.raw`|HmacUtils\s*\.\s*hmacMd5\w*)\s*\(|\.\s*(?:md5|sha1)\s*\(\s*\)`,
  ].join(''),
  'g',
);
const VERIFIER_OWNERS = [
  'HostnameVerifier',
  'TrustStrategy',
  'hostnameVerifier',
  'setDefaultHostnameVerifier',
  'setHostnameVerifier',
  String.raw`loadTrustMaterial\s*\([^()]*\)`,
];
const INSECURE_TYPES = [
  'NoopHostnameVerifier',
  'AllowAllHostnameVerifier',
  'ALLOW_ALL_HOSTNAME_VERIFIER',
  'TrustAllStrategy',
  'TrustSelfSignedStrategy',
  'InsecureTrustManagerFactory',
];
const TRUE_LAMBDA = String.raw`\{\s*\w+\s*,\s*\w+\s*->\s*true\s*\}`;
const TRUST_ALL = [
  /\boverride\s+fun\s+checkServerTrusted\s*\([^)]*\)\s*(?::\s*Unit\s*)?(?:=\s*Unit\b|\{\s*\})/g,
  new RegExp(
    String.raw`\bfun\s+verify\s*\([^)]*SSLSession[^)]*\)\s*(?::\s*Boolean\s*)?(?:=\s*true\b|\{\s*return\s+true\s*\})`,
    'g',
  ),
  new RegExp(String.raw`\b(?:${VERIFIER_OWNERS.join('|')})\s*(?:\(\s*)?${TRUE_LAMBDA}`, 'g'),
  new RegExp(String.raw`\b(?:${INSECURE_TYPES.join('|')})\b`, 'g'),
];

const CRYPTO_MESSAGES = {
  [WEAK_HASH]:
    'Hash with `MessageDigest.getInstance("SHA-256")` (or SHA-384, SHA-512, SHA3-256), sign with `Mac.getInstance("HmacSHA256")`, and hash passwords with Argon2 or bcrypt (`Argon2PasswordEncoder`, `BCryptPasswordEncoder`): MD5 and SHA-1 are broken hashes, collisions are cheap and brute force is fast. A protocol you do not control that requires one (a legacy signature, an ETag, a WebSocket accept key) is the exception.',
  [TLS_VERIFICATION_OFF]:
    'Keep certificate and host-name verification on and trust the certificate authority instead: load it into a `KeyStore` and build the `SSLContext` from `TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(keyStore) }`, use OkHttp `HandshakeCertificates.Builder().addTrustedCertificate(certificate)`, or set `-Djavax.net.ssl.trustStore` for a private CA. This trusts any certificate or host name, so anyone on the network can pose as the server, and turning it off by environment ships the switch to production.',
};

export const WEAK_HMAC_MESSAGE =
  'Sign with `Mac.getInstance("HmacSHA256")`: HMAC-MD5 rests on MD5, which is broken and no longer approved for message authentication. HMAC-SHA1 is accepted where a protocol fixes it (TOTP, OAuth 1.0a).';

function constantValue(scanned: Scanned, name: string): string | undefined {
  const declared = new RegExp(
    String.raw`\b(?:const\s+)?val\s+${escapeRegExp(name)}\s*(?::\s*String\s*)?=\s*`,
    'g',
  );
  const values = [...scanned.code.matchAll(declared)].map(
    (match) => literalAt(scanned, match.index + match[0].length)?.text,
  );
  return values.length === 1 ? values[0] : undefined;
}

function algorithmOf(scanned: Scanned, part: Span): string | undefined {
  const text = scanned.code.slice(part.start, part.end);
  const offset = part.start + text.length - text.trimStart().length;
  const literal = literalAt(scanned, offset);
  if (literal !== undefined) {
    return literal.template ? undefined : literal.text;
  }
  const source = scanned.source.slice(part.start, part.end).trim();
  const constant = ALGORITHM_CONSTANT.exec(source);
  if (constant !== null) {
    return (constant[1] ?? '').replace('_', '-').replace('HMAC-MD5', 'HmacMD5');
  }
  return /^[A-Za-z_]\w*$/.test(source) ? constantValue(scanned, source) : undefined;
}

function algorithmCalls(scanned: Scanned): { offset: number; subject: string; hmac: boolean }[] {
  return [...scanned.code.matchAll(ALGORITHM_CALL)].flatMap((match) => {
    const owner = match[1] ?? 'DigestUtils';
    const [first] = splitArguments(scanned.code, match.index + match[0].length - 1).parts;
    const algorithm = first === undefined ? undefined : algorithmOf(scanned, first);
    if (algorithm === undefined || !WEAK_ALGORITHMS[owner]?.test(algorithm)) {
      return [];
    }
    const hmac = /^HmacMD5$/i.test(algorithm);
    return [{ offset: match.index, subject: algorithm, hmac }];
  });
}

function helperCalls(scanned: Scanned): { offset: number; subject: string; hmac: boolean }[] {
  return [...scanned.code.matchAll(WEAK_HELPER)].map((match) => ({
    offset: match.index + match[0].search(/\S/),
    subject: match[0].replaceAll(/\s+/g, ''),
    hmac: match[0].includes('HmacUtils'),
  }));
}

function derivesStableKey(scanned: Scanned, offset: number): boolean {
  const header = [...scanned.code.slice(0, offset).matchAll(FUNCTION_HEAD)].at(-1);
  if (header === undefined) {
    return false;
  }
  const params = closingIndex(scanned.code, header.index + header[0].length - 1);
  const open = scanned.code.indexOf('{', params);
  const end = open < 0 || open > offset ? offset : closingIndex(scanned.code, open);
  if (end < offset) {
    return false;
  }
  const lineEnd = scanned.code.indexOf('\n', end);
  const body = scanned.source.slice(header.index, lineEnd < 0 ? scanned.source.length : lineEnd);
  const [, name = ''] = header;
  return (STABLE_KEY.test(name) || NAME_BASED_UUID.test(body)) && !SECRET_WORD.test(body);
}

export function weakHashes(scanned: Scanned): Reported[] {
  return [...algorithmCalls(scanned), ...helperCalls(scanned)]
    .filter(({ offset, hmac }) => hmac || !derivesStableKey(scanned, offset))
    .map(({ offset, subject, hmac }) => ({
      rule: WEAK_HASH,
      offset,
      subject,
      ...(hmac ? { message: WEAK_HMAC_MESSAGE } : {}),
    }));
}

export function disabledTlsVerification(scanned: Scanned): Ruled[] {
  const offsets = TRUST_ALL.flatMap((pattern) =>
    [...scanned.code.matchAll(pattern)]
      .map(({ index }) => index)
      .filter((index) => !inImport(scanned.code, index)),
  );
  return [...new Set(offsets)]
    .toSorted((left, right) => left - right)
    .map((offset) => ({ rule: TLS_VERIFICATION_OFF, offset }));
}

export const kotlinSourceRules = {
  messages: CRYPTO_MESSAGES,
  main: [weakHashes, disabledTlsVerification],
};
