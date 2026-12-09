const LEADING_DASHES = /^-+/u;
const INLINE_VALUE = /=.*$/u;
const CHARACTERS_PER_ALLOWED_EDIT = 3;

function cellAt(cells: readonly number[], index: number): number {
  return Number(cells[index]);
}

function isSwap(
  left: readonly string[],
  right: readonly string[],
  [i, j]: readonly [number, number],
): boolean {
  return i > 0 && j > 0 && left[i] === right[j - 1] && left[i - 1] === right[j];
}

export function editDistance(leftText: string, rightText: string): number {
  const left = Array.from(leftText);
  const right = Array.from(rightText);
  let previousRow: number[] = [];
  let row = Array.from({ length: right.length + 1 }, (_, index) => index);
  for (const [leftIndex, leftCharacter] of left.entries()) {
    const next: number[] = [leftIndex + 1];
    for (const [rightIndex, rightCharacter] of right.entries()) {
      next.push(
        Math.min(
          cellAt(row, rightIndex + 1) + 1,
          cellAt(next, rightIndex) + 1,
          cellAt(row, rightIndex) + (leftCharacter === rightCharacter ? 0 : 1),
          isSwap(left, right, [leftIndex, rightIndex])
            ? cellAt(previousRow, rightIndex - 1) + 1
            : Number.POSITIVE_INFINITY,
        ),
      );
    }
    previousRow = row;
    row = next;
  }
  return cellAt(row, right.length);
}

function comparable(name: string): string {
  return name.replace(LEADING_DASHES, '').replace(INLINE_VALUE, '').toLowerCase();
}

export function closestMatch(input: string, candidates: readonly string[]): string | undefined {
  const wanted = comparable(input);
  const limit = Math.max(1, Math.floor(wanted.length / CHARACTERS_PER_ALLOWED_EDIT));
  let closest: string | undefined;
  let closestDistance = limit + 1;
  for (const candidate of candidates.filter((name: string) => comparable(name)[0] === wanted[0])) {
    const distance = editDistance(wanted, comparable(candidate));
    if (distance < closestDistance) {
      closest = candidate;
      closestDistance = distance;
    }
  }
  return closest;
}

export function didYouMean(input: string, candidates: readonly string[], quote = '"'): string {
  const closest = closestMatch(input, candidates);
  return closest === undefined ? '' : `. Did you mean ${quote}${closest}${quote}?`;
}

export function suggestionOrAllowed(
  input: string,
  candidates: readonly string[],
  allowedLabel = 'Allowed keys',
): string {
  const suggestion = didYouMean(input, candidates);
  return suggestion === '' ? `. ${allowedLabel}: ${candidates.join(', ')}` : suggestion;
}
