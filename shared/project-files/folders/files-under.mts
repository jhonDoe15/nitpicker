import { byText } from '../../text-order/by-text.mts';

const CHARACTER_AFTER_SEPARATOR = '0';

function firstAtOrAfter(sorted: readonly string[], text: string): number {
  let low = 0;
  let high = sorted.length;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    if (byText(String(sorted[middle]), text) < 0) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return low;
}

export function filesUnderFolder(sorted: readonly string[], folder: string): string[] {
  const prefix = `${folder}/`;
  const past = `${folder}${CHARACTER_AFTER_SEPARATOR}`;
  return sorted.slice(firstAtOrAfter(sorted, prefix), firstAtOrAfter(sorted, past));
}
