import { TROUBLESHOOTING_ANCHORS, troubleshootingSentence } from '../troubleshooting.mts';

export function linkSentence(key: string): string {
  const anchor = Object.entries(TROUBLESHOOTING_ANCHORS).find(([name]) => name === key)?.[1];
  const sentence = troubleshootingSentence(anchor);
  if (sentence === undefined) {
    throw new Error(`No troubleshooting anchor named ${key}`);
  }
  return sentence;
}
