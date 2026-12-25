type Tree = { value: number; children: Tree[] };
declare const more: number;
const DEEPEST = 5;

export function leavesPast(node: Tree, depth: number): number {
  if (depth > DEEPEST || node.value === 0) {
    return 0;
  }
  return node.children.map((child) => leavesPast(child, depth + 1)).length;
}

export const runsBelow = (node: Tree | undefined, depth = 0): number =>
  node !== undefined && depth < DEEPEST ? runsBelow(node.children[0], 1 + depth) : 0;

export function afterAnd(node: Tree, depth: number): boolean {
  return !(depth >= 5) && afterAnd(node, depth + 1);
}

export function afterOr(node: Tree, depth: number): boolean {
  return 5 < depth || afterOr(node, depth + 1);
}

export function onlyFirst(node: Tree, depth: number): void {
  if (depth === 0) {
    onlyFirst(node, depth + 1);
  }
}

export function inElse(node: Tree, depth: number): void {
  if (depth >= DEEPEST) {
    node.value = 0;
  } else {
    inElse(node, depth + 1);
  }
}

export function inCase(node: Tree, depth: number): void {
  switch (node.value) {
    case 1:
      if (depth !== 0) throw new Error('deep');
      inCase(node, depth + 2);
      break;
    default:
  }
}

export function first(node: Tree, depth: number): number {
  return depth > DEEPEST ? 0 : second(depth, node);
}

function second(level: number, node: Tree): number {
  return first(node, level + 1);
}

export function unchanged(node: Tree, depth: number): number {
  return depth > DEEPEST ? 0 : unchanged(node, depth);
}

export function neverCompared(node: Tree, depth: number): number {
  return node.value > 5 ? 0 : neverCompared(node, depth + 1);
}

export function setBack(node: Tree, depth: number): number {
  if (depth > DEEPEST) {
    return 0;
  }
  depth = 0;
  return setBack(node, depth + 1);
}

export function goesOn(node: Tree, depth: number): number {
  if (depth > DEEPEST) {
    node.value = 0;
  }
  return goesOn(node, depth + 1);
}

export function comparedForSome(node: Tree, depth: number): number {
  if (depth > DEEPEST && node.value > 1) {
    return 0;
  }
  return comparedForSome(node, depth + 1);
}

export function pastTheStack(node: Tree, depth: number): number {
  return depth > 1_000_000 ? 0 : pastTheStack(node, depth + 1);
}

export function limitOfTheCaller(node: Tree, depth: number, most: number): number {
  return depth > most ? 0 : limitOfTheCaller(node, depth + 1, most);
}

export function inTheTest(node: Tree, depth: number): number {
  return depth > DEEPEST || inTheTest(node, depth + 1) > 0 ? 0 : inTheTest(node, 0);
}

export function wrongSide(node: Tree, depth: number): number {
  return depth > DEEPEST ? wrongSide(node, depth + 1) : 0;
}

export function countsBySteps(node: Tree, depth: number): number {
  return depth > DEEPEST ? 0 : countsBySteps(node, depth + more);
}

export function hidden(...rest: [Tree, number]): number {
  return rest[1] > DEEPEST ? 0 : hidden(...rest);
}

export function lowerOne(node: Tree, depth: number): number {
  return depth > DEEPEST ? 0 : upperOne(node, depth + 1);
}

export function upperOne(node: Tree, depth: number): number {
  return node.value > 0 ? upperOne(node, depth + 1) : lowerOne(node, depth);
}
