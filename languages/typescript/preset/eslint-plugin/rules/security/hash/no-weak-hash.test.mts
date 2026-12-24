import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as noWeakHash } from './no-weak-hash.mts';

const tester = typescriptRuleTester();
const weak = (algorithm: string) => [{ messageId: 'weakHash', data: { algorithm } }];
const pkg = (name: string) => [{ messageId: 'weakPackage', data: { name } }];
const weakCase = (code: string, algorithm: string) => ({ code, errors: weak(algorithm) });
const pkgCase = (code: string, name: string) => ({ code, errors: pkg(name) });
const CRYPTO = 'import { createHash, createHmac } from "node:crypto";';

tester.run('no-weak-hash', noWeakHash, {
  valid: [
    ...[
      "import { createHash } from 'node:crypto'; function cacheKey(url) { return createHash('md5').update(url).digest('hex'); }",
      "import { createHash } from 'node:crypto'; const shardOf = (id) => createHash('sha1').update(id).digest()[0];",
      "import { createHash } from 'node:crypto'; const store = { 'plain': () => 1, cacheKey: (id) => createHash('sha1').update(id).digest() };",
    ].map((code) => ({ code })),
    'import * as CryptoJS from "crypto-js"; export const id = (s, k) => CryptoJS.HmacSHA1(s, k);',
    'const subtle = crypto.subtle; export const key = (raw) => subtle.importKey("raw", raw, { name: "HMAC", hash: "SHA-1" }, false, ["sign"]);',
    `${CRYPTO} export const sign = (s, k) => createHmac("sha1", k).update(s).digest();`,
    `${CRYPTO} export const id = (s) => createHash("sha256").update(s).digest("hex");`,
    `${CRYPTO} export const id = (s) => createHash("sha512").update(s).digest("hex");`,
    `${CRYPTO} export const id = (s) => createHash("sha3-256").update(s).digest("hex");`,
    `${CRYPTO} export const sign = (s, k) => createHmac("sha256", k).update(s).digest();`,
    'import crypto from "node:crypto"; export const id = (s) => crypto.createHash("sha384").update(s).digest();',
    `${CRYPTO} const ALGORITHM = "sha256"; export const id = (s) => createHash(ALGORITHM).update(s).digest();`,
    `${CRYPTO} export const id = (s, algorithm) => createHash(algorithm).update(s).digest();`,
    `${CRYPTO} export const id = (s, algorithm = "sha256") => createHash(algorithm).update(s).digest();`,
    'import { pbkdf2Sync } from "node:crypto"; export const key = (p, s) => pbkdf2Sync(p, s, 600000, 32, "sha256");',
    'export const names = ["md5", "sha1"]; export const label = (n) => names.includes(n);',
    'export const log = (m) => logger.warn("md5 is not supported");',
    'export async function id(data) { return crypto.subtle.digest("SHA-256", data); }',
    'export async function id(data) { return crypto.subtle.digest({ name: "SHA-512" }, data); }',
    'const rows = { algorithm: "sha256" }; export const config = rows;',
    'import { MD5 } from "other-lib"; export const id = (s) => MD5(s);',
    'import CryptoJS from "crypto-js"; export const id = (s) => CryptoJS.SHA256(s);',
    'export function checksum(text) { return text.length; }',
    'export const a = hashOf("sha256", data);',
  ],
  invalid: [
    ...[
      "import { createHash } from 'node:crypto'; function cacheKey(password) { return createHash('md5').update(password).digest('hex'); }",
      "import { createHash } from 'node:crypto'; class SessionStore { shardOf(id) { return createHash('md5').update(id).digest('hex'); } }",
      "import { createHash } from 'node:crypto'; function fingerprint(value) { return createHash('md5').update(value).digest('hex'); }",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const passwordCacheKey = (v) => createHash('md5').update(v).digest('hex');",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const apiKeyShard = function (v) { return createHash('md5').update(v).digest('hex'); };",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const SessionStore = class { shardOf(v) { return createHash('md5').update(v).digest('hex'); } };",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const passwords = { bucketOf(v) { return createHash('md5').update(v).digest('hex'); } };",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; function verifyPassword(input) { const cacheKey = (x) => createHash('md5').update(x).digest('hex'); return cacheKey(input); }",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; function cacheKey(k, d) { return createSign('sha1').update(d).sign(k); }",
      "import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; function shardOf(a, b) { return pbkdf2Sync(a, b, 1, 16, 'md5'); }",
      "import { createHash } from 'node:crypto'; const store = { 'cacheKey': (id) => createHash('md5').update(id).digest() };",
      "import { createHash } from 'node:crypto'; const store = { ['cacheKey']: (id) => createHash('md5')['update'](id).digest() };",
    ].map((code) => ({ code, errors: [{ messageId: 'weakHash' }] })),
    {
      code: `${CRYPTO} export const id = (s) => createHash("md5").update(s).digest("hex");`,
      errors: weak('md5'),
    },
    {
      code: `${CRYPTO} export const id = (s) => createHash("sha1").update(s).digest("hex");`,
      errors: weak('sha1'),
    },
    {
      code: `${CRYPTO} export const id = (s) => createHash("SHA-1").update(s).digest("hex");`,
      errors: weak('SHA-1'),
    },
    {
      code: 'import crypto from "node:crypto"; export const id = (s) => crypto.createHash("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'import * as c from "crypto"; export const id = (s) => c.createHash("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'import { createHash as digestOf } from "crypto"; export const id = (s) => digestOf("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'const crypto = require("crypto"); exports.id = (s) => crypto.createHash("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'const { createHash } = require("node:crypto"); exports.id = (s) => createHash("sha1").update(s).digest();',
      errors: weak('sha1'),
    },
    {
      code: 'exports.id = (s) => require("crypto").createHash("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'import crypto from "node:crypto"; const { createHash: make } = crypto; export const id = (s) => make("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'import crypto from "node:crypto"; const make = crypto.createHash; export const id = (s) => make("md5").update(s).digest();',
      errors: weak('md5'),
    },
    {
      code: 'import crypto from "node:crypto"; const make = crypto.createHash.bind(crypto); export const id = (s) => make("sha1").update(s).digest();',
      errors: weak('sha1'),
    },
    {
      code: `${CRYPTO} const ALGORITHM = "md5"; export const id = (s) => createHash(ALGORITHM).update(s).digest();`,
      errors: weak('md5'),
    },
    {
      code: `${CRYPTO} const ALGORITHM = "sha1" as const; export const id = (s) => createHash(ALGORITHM).update(s).digest();`,
      errors: weak('sha1'),
    },
    {
      code: `${CRYPTO} const CONFIG = { hash: "md5" }; export const id = (s) => createHash(CONFIG.hash).update(s).digest();`,
      errors: weak('md5'),
    },
    {
      code: `${CRYPTO} const FIRST = "md5"; const SECOND = FIRST; export const id = (s) => createHash(SECOND).update(s).digest();`,
      errors: weak('md5'),
    },
    {
      code: `${CRYPTO} export const id = (s) => createHash(process.env.HASH ?? "md5").update(s).digest();`,
      errors: weak('md5'),
    },
    {
      code: `${CRYPTO} export const id = (s, fast) => createHash(fast ? "md5" : "sha256").update(s).digest();`,
      errors: weak('md5'),
    },
    weakCase(
      `${CRYPTO} export const id = (s, algorithm = "md5") => createHash(algorithm).update(s).digest();`,
      'md5',
    ),
    weakCase(
      `${CRYPTO} export const id = (s) => createHash("MD5".toLowerCase()).update(s).digest();`,
      'MD5',
    ),
    weakCase(`${CRYPTO} export const id = (s) => createHash(\`sha1\`).update(s).digest();`, 'sha1'),
    weakCase(
      'import { pbkdf2Sync } from "node:crypto"; export const key = (p, s) => pbkdf2Sync(p, s, 1000, 32, "sha1");',
      'sha1',
    ),
    weakCase(
      'import { createSign } from "node:crypto"; export const sig = () => createSign("RSA-SHA1");',
      'RSA-SHA1',
    ),
    weakCase('import { hash } from "node:crypto"; export const id = (s) => hash("md5", s);', 'md5'),
    weakCase(
      'export async function id(data) { return crypto.subtle.digest("SHA-1", data); }',
      'SHA-1',
    ),
    weakCase(
      'export async function id(data) { return globalThis.crypto.subtle.digest({ name: "SHA-1" }, data); }',
      'SHA-1',
    ),
    weakCase(
      'import { md5 } from "other"; export const id = (s) => md5(s); export const sums = (s) => hashWith("md5", s);',
      'md5',
    ),
    weakCase('export const id = (s) => digest(s, { algorithm: "sha1" });', 'sha1'),
    weakCase(
      'import hash from "object-hash"; export const id = (o) => hash(o, { algorithm: "md5" });',
      'md5',
    ),
    weakCase('export const CONFIG = { hashAlgorithm: "md5" };', 'md5'),
    pkgCase('import md5 from "md5"; export const id = (s) => md5(s);', 'md5'),
    pkgCase('import { Md5 } from "ts-md5"; export const id = (s) => Md5.hashStr(s);', 'ts-md5'),
    pkgCase('const sha1 = require("sha1"); exports.id = (s) => sha1(s);', 'sha1'),
    weakCase(
      'import CryptoJS from "crypto-js"; export const id = (s) => CryptoJS.MD5(s).toString();',
      'MD5',
    ),
    weakCase(
      'import { SHA1 } from "crypto-js"; export const id = (s) => SHA1(s).toString();',
      'SHA1',
    ),
  ],
});

const NODE_CRYPTO = 'import crypto from "node:crypto"; ';

tester.run('no-weak-hash on indirect bindings and unnamed callees', noWeakHash, {
  valid: [
    'export const run = (getHasher) => getHasher()("md5");',
    'export const run = (computeHash, data, key) => computeHash(data, { [key]: "md5" });',
    'export const run = (computeHash, data, options) => computeHash(data, { ...options, label: "md5" });',
    `${NODE_CRYPTO}export const run = () => { const { ...others } = crypto; return others("md5"); };`,
    `${NODE_CRYPTO}export const run = () => { const { webcrypto: { subtle } } = crypto; return subtle("md5"); };`,
    'export const run = (list) => { for (const { createHash: make } of list) make("md5"); };',
    'declare const { createHash: make }: Hashing; make("md5");',
  ],
  invalid: [
    {
      code: 'const { createHash, ...rest } = require("node:crypto"); createHash("md5");',
      errors: weak('md5'),
    },
    {
      code: `${NODE_CRYPTO}export const run = () => { const { randomBytes: random, createHash: digest = fallback } = crypto; return digest("md5"); };`,
      errors: weak('md5'),
    },
    {
      code: 'import { createSHA1 } from "hash-wasm"; export const run = (factory) => factory()(createSHA1);',
      errors: pkg('createSHA1 from hash-wasm'),
    },
    {
      code: 'import { createSHA1 } from "hash-wasm"; export const algorithm = createSHA1;',
      errors: pkg('createSHA1 from hash-wasm'),
    },
    {
      code: 'import CryptoJS from "crypto-js"; export const run = (create) => create(CryptoJS.algo.SHA1);',
      errors: weak('SHA1'),
    },
  ],
});
