import { startEngineEvidence } from '../engine/engine-evidence.mts';

export function evidenceIn(measure: string, text: string, file: string): readonly string[] {
  return startEngineEvidence([{ file, text, measures: [measure] }])()[0]?.[measure] ?? [];
}
