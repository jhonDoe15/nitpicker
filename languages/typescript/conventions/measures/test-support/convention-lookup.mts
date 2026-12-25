import { detectConventions } from '../../../../../shared/conventions/detect.mts';
import type {
  Convention,
  DetectedEntry,
} from '../../../../../shared/conventions/convention-types.mts';

export function detectedFor(
  request: Parameters<typeof detectConventions>[0],
  id: string,
): DetectedEntry {
  const detected = detectConventions(request)[id];
  if (detected === undefined) {
    throw new Error(`No detection for ${id}`);
  }
  return detected;
}

export function measureOf(
  definitions: readonly Convention[],
  id: string,
): (text: string | undefined, file?: string) => unknown {
  const definition = definitions.find((found) => found.id === id);
  if (definition?.measure === undefined) {
    throw new Error(`No convention ${id}`);
  }
  return (text, file = '') => definition.measure?.(text, file);
}
