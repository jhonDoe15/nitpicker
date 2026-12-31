import { describe, expect, it } from 'vitest';
import {
  javaOptions,
  toolHeapFlags,
  toolSlots,
  withToolHeap,
  shortRunEnvironment,
} from './tool-slots.mts';

const GIB = 1024 ** 3;

describe('toolSlots', () => {
  it('runs one tool per core when memory is plenty', () => {
    expect(toolSlots(4, 16 * GIB)).toBe(4);
  });

  it('runs fewer tools than cores when memory is short', () => {
    expect(toolSlots(16, 8 * GIB)).toBe(4);
  });

  it('runs at least one tool', () => {
    expect(toolSlots(4, GIB)).toBe(1);
  });
});

describe('toolHeapFlags', () => {
  it('splits three quarters of the memory between the slots', () => {
    expect(toolHeapFlags(4)[0]).toBe('-XX:MaxRAMPercentage=18.8');
    expect(toolHeapFlags(1)[0]).toBe('-XX:MaxRAMPercentage=75.0');
  });

  it('takes the part of the memory the run may plan with, never below what a slot needs', () => {
    expect(toolHeapFlags(4, 0.8, 16 * GIB)[0]).toBe('-XX:MaxRAMPercentage=15.0');
    expect(toolHeapFlags(4, 0.5, 16 * GIB)[0]).toBe('-XX:MaxRAMPercentage=9.4');
    expect(toolHeapFlags(1, 0.5, 2 * GIB)[0]).toBe('-XX:MaxRAMPercentage=75.0');
  });

  it('asks the collector to keep the heap near the live data instead of growing it to the ceiling', () => {
    expect(toolHeapFlags(4)).toEqual(['-XX:MaxRAMPercentage=18.8', '-XX:GCTimeRatio=4']);
  });
});

describe('withToolHeap', () => {
  it('puts the slot heap before the flags already set', () => {
    expect(withToolHeap(['-Dfile.encoding=UTF-8'], 2)).toEqual([
      '-XX:MaxRAMPercentage=37.5',
      '-XX:GCTimeRatio=4',
      '-Dfile.encoding=UTF-8',
    ]);
  });

  it.each([['-Xmx2g'], ['-XX:MaxRAMPercentage=50'], ['-XX:InitialRAMPercentage=10']])(
    'keeps the heap the user sized with %s',
    (flag) => {
      expect(withToolHeap([flag], 4)).toEqual([flag]);
    },
  );
});

describe('javaOptions', () => {
  it('sizes the heap alone when the environment sets no options', () => {
    expect(javaOptions(2, {})).toBe('-XX:MaxRAMPercentage=37.5 -XX:GCTimeRatio=4');
  });

  it('keeps the options of the environment after the slot heap', () => {
    expect(javaOptions(2, { JDK_JAVA_OPTIONS: ' -Dfile.encoding=UTF-8  -Dx=1 ' })).toBe(
      '-XX:MaxRAMPercentage=37.5 -XX:GCTimeRatio=4 -Dfile.encoding=UTF-8 -Dx=1',
    );
  });
});

describe('shortRunEnvironment', () => {
  it('starts Maven with the fast compiler alone and keeps the rest of the environment', () => {
    expect(shortRunEnvironment({ PATH: '/bin' })).toEqual({
      PATH: '/bin',
      MAVEN_OPTS: '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m',
    });
  });

  it("puts the user's Maven options last, where they win", () => {
    expect(shortRunEnvironment({ MAVEN_OPTS: '-Xmx1g -XX:TieredStopAtLevel=4' })).toEqual({
      MAVEN_OPTS:
        '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m -Xmx1g -XX:TieredStopAtLevel=4',
    });
  });
});
