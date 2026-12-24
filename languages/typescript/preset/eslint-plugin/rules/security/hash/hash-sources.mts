import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../analysis/constant-resolution.mts';
import { callName, staticKey } from '../security-values.mts';

const SIGNATURE_PREFIX = '(?:(?:rsa|dsa|ecdsa)-(?:with-)?)?';
const WEAK_DIGEST = '(?:md[245]|sha-?1|ripemd-?160|rmd-?160)';
const SIGNATURE_SUFFIX = '(?:-?with-?(?:rsa|dsa)?-?encryption|-?with-?rsa)?';
const WEAK_NAME = new RegExp(`^${SIGNATURE_PREFIX}${WEAK_DIGEST}${SIGNATURE_SUFFIX}$`, 'u');
const MD_NAME = /^(?:hmac)?md[245]$/iu;
const HMAC_CALL = /hmac/iu;
const OTP_KEYS = new Set<string | undefined>([
  'digits',
  'period',
  'step',
  'counter',
  'window',
  'secret',
  'issuer',
]);

const WEAK_PACKAGES = new Set([
  'md5',
  'md5.js',
  'js-md5',
  'blueimp-md5',
  'spark-md5',
  'ts-md5',
  'sha1',
  'js-sha1',
  'crypto-js/md5',
  'crypto-js/sha1',
]);
const HMAC_PACKAGES = new Map([
  ['crypto-js/hmac-md5', 'md5'],
  ['crypto-js/hmac-sha1', 'sha1'],
]);
const NOBLE_WEAK = new Set(['md5', 'sha1', 'ripemd160']);
const HASH_WASM_WEAK = new Set([
  'md4',
  'md5',
  'sha1',
  'ripemd160',
  'createMD4',
  'createMD5',
  'createSHA1',
  'createRIPEMD160',
]);
const NAMED_SOURCES = new Map([
  ['@noble/hashes/legacy', NOBLE_WEAK],
  ['@noble/hashes/legacy.js', NOBLE_WEAK],
  ['@noble/hashes/sha1', NOBLE_WEAK],
  ['@noble/hashes/sha1.js', NOBLE_WEAK],
  ['@noble/hashes/ripemd160', NOBLE_WEAK],
  ['@noble/hashes/ripemd160.js', NOBLE_WEAK],
  ['hash-wasm', HASH_WASM_WEAK],
]);

export function isWeakPackage(source: string | undefined): boolean {
  return source !== undefined && WEAK_PACKAGES.has(source);
}

export function hmacPackageAlgorithm(source: string | undefined): string | undefined {
  return source === undefined ? undefined : HMAC_PACKAGES.get(source);
}

export function isWeak(text: string): boolean {
  return WEAK_NAME.test(text.toLowerCase().replaceAll(/[\s_]/gu, '-'));
}

export function isMessageDigest(text: string): boolean {
  return MD_NAME.test(text.replace(/^create/u, ''));
}

export function weakNamedImports(source: string): ReadonlySet<string> | undefined {
  return NAMED_SOURCES.get(source);
}

export function packageSource(node: TSESTree.Node): string | undefined {
  if (node.type === AST_NODE_TYPES.ImportDeclaration) {
    return node.source.value;
  }
  const isRequire =
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    node.callee.name === 'require';
  return isRequire ? stringValue(node.arguments[0]) : undefined;
}

export function isHmacCall(call: TSESTree.CallExpression): boolean {
  return HMAC_CALL.test(callName(call) ?? '');
}

function isPassedToHmac(created: TSESTree.CallExpression): boolean {
  const outer = created.parent;
  return (
    outer.type === AST_NODE_TYPES.CallExpression &&
    outer.arguments.includes(created) &&
    isHmacCall(outer)
  );
}

export function isHmacArgument(identifier: TSESTree.Identifier): boolean {
  const owner = identifier.parent;
  if (owner.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  if (owner.arguments.includes(identifier)) {
    return isHmacCall(owner);
  }
  return owner.callee === identifier && isPassedToHmac(owner);
}

export function isHmacOptions(object: TSESTree.Node | undefined): boolean {
  const entries = object?.type === AST_NODE_TYPES.ObjectExpression ? object.properties : [];
  return entries.some((entry) => {
    const key = staticKey(entry);
    return (
      OTP_KEYS.has(key) ||
      (key === 'name' &&
        entry.type === AST_NODE_TYPES.Property &&
        stringValue(entry.value)?.toUpperCase() === 'HMAC')
    );
  });
}
