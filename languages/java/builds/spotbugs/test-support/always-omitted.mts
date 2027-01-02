import { DROPPED_DETECTORS, FILTERED_DETECTORS } from '../detectors/spotbugs-dropped.mts';

export const ALWAYS_OMITTED = [
  ...Object.keys(DROPPED_DETECTORS),
  ...Object.keys(FILTERED_DETECTORS),
].join(',');
