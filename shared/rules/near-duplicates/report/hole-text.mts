import { listNames } from '../../../messages/messages.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import { shortText } from '../../../near-duplicates/unit-parts.mts';
import type { NearHole } from '../near-types.mts';

const SHOWN_TEXT = 40;
const SHOWN_BEFORE = 12;
const TYPE_HOME = /^(?<pointers>\**)[\w./~-]+#(?=\w+$)/u;

function valueText({ value }: TreeNode): string {
  return value ?? '';
}

function withoutSharedPrefix(value: string, other: string): string {
  const own = value.replace(/^[a-z]+:/u, '');
  const theirs = other.replace(/^[a-z]+:/u, '');
  const shared = Array.from(own).findIndex((character, index) => character !== theirs[index]);
  const cut = own.slice(0, shared === -1 ? own.length : shared).search(/[^./]*$/u);
  return own.slice(cut);
}

function placeOf({ kind, start }: TreeNode): string {
  return start === undefined ? `the ${kind}` : `the ${kind} on line ${String(start)}`;
}

function nodeText(node: TreeNode, other: TreeNode): string {
  if (node.kind === 'name' && node.text === other.text) {
    return withoutSharedPrefix(valueText(node), valueText(other));
  }
  return node.text === undefined ? placeOf(node) : shortText(node.text, SHOWN_TEXT);
}

function holeText(node: TreeNode, other: TreeNode): string {
  if (node.kind === 'none') {
    return 'nothing';
  }
  if (node.kind === 'literal') {
    return shortText(valueText(node), SHOWN_TEXT);
  }
  if (node.kind === 'type') {
    return shortText(valueText(node).replace(TYPE_HOME, '$<pointers>'), SHOWN_TEXT);
  }
  return nodeText(node, other);
}

function textFromDifference(node: TreeNode, other: TreeNode): string {
  const own = Array.from(valueText(node));
  const theirs = Array.from(valueText(other));
  const first = own.findIndex((character, index) => character !== theirs[index]);
  const start = Math.max(0, (first === -1 ? own.length : first) - SHOWN_BEFORE);
  return `...${shortText(own.slice(start).join(''), SHOWN_TEXT)}`;
}

function holeTexts(here: TreeNode, there: TreeNode): string {
  const texts = [holeText(here, there), holeText(there, here)];
  const [own, other] = texts;
  if (own !== other) {
    return texts.join(' / ');
  }
  const cut = [textFromDifference(here, there), textFromDifference(there, here)];
  return (cut[0] === cut[1] ? [placeOf(here), placeOf(there)] : cut).join(' / ');
}

export function holeList(parameters: readonly NearHole[]): string {
  return listNames(parameters.map(({ a: first, b: copy }) => holeTexts(copy, first)));
}
