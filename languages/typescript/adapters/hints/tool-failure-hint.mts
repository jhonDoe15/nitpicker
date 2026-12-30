import {
  TROUBLESHOOTING_ANCHORS,
  failureText,
} from '../../../../shared/messages/troubleshooting.mts';

export const PEER_TOOLS = [
  '@types/node',
  '@vitest/coverage-v8',
  'jest',
  'mocha',
  'typescript',
  'vitest',
];
const MISSING_PACKAGE = /Cannot find (?:package|module) '([^']+)' imported from/u;

function packageOf(specifier: string): string {
  const segments = specifier.split('/');
  return segments.slice(0, specifier.startsWith('@') ? 2 : 1).join('/');
}

function failureAnchor(message: string): string {
  const specifier = MISSING_PACKAGE.exec(message)?.[1];
  return specifier !== undefined && PEER_TOOLS.includes(packageOf(specifier))
    ? TROUBLESHOOTING_ANCHORS.missingPeer
    : TROUBLESHOOTING_ANCHORS.typescriptToolFails;
}

const GENERATED_BASE = /Cannot read file '(?:[^']*[\\/])?\.(?:svelte-kit|nuxt)[\\/][^']*'/u;

/** What to do about a tsconfig that SvelteKit or Nuxt has yet to generate; nothing for any other message. */
export function generatedConfigAdvice(message: string): string | undefined {
  return GENERATED_BASE.test(message)
    ? 'The framework generates that tsconfig: run "svelte-kit sync" or "nuxt prepare" and run again.'
    : undefined;
}

export function withTypeScriptHint(error: unknown): Error {
  const message = error instanceof Error ? error.message : String(error);
  const text = failureText(error, failureAnchor(message));
  const advice = generatedConfigAdvice(message);
  return new Error(advice === undefined ? text : `${text}\n${advice}`, { cause: error });
}
