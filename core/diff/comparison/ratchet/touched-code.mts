import type {
  ChangedLines,
  MatchedCode,
  TouchedEntry,
  TrackedFinding,
} from '../model/finding-types.mts';
import { overlapsRanges } from './line-spans.mts';

function isInTouchedCode(finding: TrackedFinding, touchedCode: MatchedCode | undefined): boolean {
  if (touchedCode === undefined || !isStrictEnforceable(finding, touchedCode)) {
    return false;
  }
  const changed = touchedCode.changedLines.get(finding.path);
  return (
    changed !== undefined &&
    (changed.added ||
      (appliesToEditedLines(finding, touchedCode) && isOnEditedLines(finding, changed.ranges)))
  );
}

function isStrictEnforceable(finding: TrackedFinding, touchedCode: MatchedCode): boolean {
  return (
    finding.classification === 'enforceable' && touchedCode.isStrictRule(finding.rule, finding)
  );
}

function appliesToEditedLines(finding: TrackedFinding, touchedCode: MatchedCode): boolean {
  return (
    finding.ratchet?.existingCodeOnly !== true ||
    touchedCode.mustMeetOnEditedLines?.(finding.rule, finding) === true
  );
}

function isOnEditedLines(finding: TrackedFinding, ranges: TouchedEntry['ranges']): boolean {
  const line = finding.location?.line;
  return line !== undefined && overlapsRanges(ranges, [line, finding.location?.endLine ?? line]);
}

function isOnAddedLine(finding: TrackedFinding, touchedCode: ChangedLines | undefined): boolean {
  const line = finding.location?.line;
  const inserted = touchedCode?.changedLines.get(finding.path)?.inserted;
  return (
    finding.ratchet?.existingCodeOnly === true &&
    line !== undefined &&
    (inserted ?? []).some(([start, end]) => start <= line && line <= end)
  );
}

export function isHeldOnTouchedLine(
  finding: TrackedFinding,
  touchedCode: MatchedCode | undefined,
): boolean {
  return isInTouchedCode(finding, touchedCode) || isOnAddedLine(finding, touchedCode);
}

export function isOnInsertedLine(
  finding: TrackedFinding,
  touchedCode: ChangedLines | undefined,
): boolean {
  const line = finding.location?.line;
  const changed = touchedCode?.changedLines.get(finding.path);
  return (
    line !== undefined &&
    changed !== undefined &&
    (changed.added || (changed.inserted ?? []).some(([start, end]) => start <= line && line <= end))
  );
}

export function isOnLoneInsertedLine(
  finding: TrackedFinding,
  touchedCode: ChangedLines | undefined,
): boolean {
  const line = finding.location?.line;
  const changed = touchedCode?.changedLines.get(finding.path);
  return (
    line !== undefined &&
    changed !== undefined &&
    !changed.added &&
    (changed.inserted ?? []).some(([start, end]) => start === line && end === line)
  );
}

export function isBelowChange(
  finding: TrackedFinding,
  touchedCode: ChangedLines | undefined,
): boolean {
  const line = finding.location?.line;
  const ranges = touchedCode?.changedLines.get(finding.path)?.ranges ?? [];
  return line !== undefined && ranges.some(([start]) => start < line);
}

export function isOnUnchangedLine(
  finding: TrackedFinding,
  touchedCode: ChangedLines | undefined,
): boolean {
  const line = finding.location?.line;
  if (line === undefined) {
    return false;
  }
  const changed = touchedCode?.changedLines.get(finding.path);
  return (
    changed === undefined ||
    !(changed.added || changed.ranges.some(([start, end]) => start <= line && line <= end))
  );
}
