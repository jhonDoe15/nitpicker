import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  liveToolText,
  pinnedToolTextVersion,
  readToolText,
  TOOL_TEXT_TOOLS,
} from './tool-text.mts';

describe('the JVM rule text snapshots', () => {
  it.each(TOOL_TEXT_TOOLS)(
    'come from the %s version that nitpicker.init.gradle pins (npm run gen:rules -- --refresh-jvm)',
    (tool) => {
      expect(readToolText(tool).version).toBe(pinnedToolTextVersion(tool));
    },
  );
});

describe('reading the rule text of the pinned tools', () => {
  it('refuses a tool it has no extractor for', () => {
    expect(() => pinnedToolTextVersion('findbugs')).toThrow(new Error('Unknown tool findbugs'));
  });

  it('names the command that cannot be started, with why', () => {
    const maven = path.join(import.meta.dirname, 'no-such-maven');

    expect(() => liveToolText('pmd', { maven })).toThrow(`${maven} failed: spawnSync`);
  });

  it('names a command that fails and passes its error output on', () => {
    expect(() => liveToolText('pmd', { maven: process.execPath })).toThrow(
      `${process.execPath} failed: ${process.execPath}: bad option`,
    );
  });

  it('names a command that fails without saying why', () => {
    expect(() => liveToolText('pmd', { maven: 'false' })).toThrow(new Error('false failed: '));
  });
});
