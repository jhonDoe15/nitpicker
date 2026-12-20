import { describe, expect, it } from 'vitest';
import { type ProcessFiles, treeResidentMegabytes } from './tree-size.mts';

function files(texts: Readonly<Record<string, string>>): ProcessFiles {
  return {
    text: (file) => texts[file],
    names: (folder) =>
      Object.keys(texts)
        .filter((file) => file.startsWith(`${folder}/`))
        .map((file) => file.slice(folder.length + 1).split('/')[0] ?? ''),
  };
}

describe('tree resident size', () => {
  it('adds the resident size of every process under the first one, through all their threads', () => {
    const proc = files({
      '/proc/10/status': 'Name:\tengine\nVmRSS:\t  102400 kB\n',
      '/proc/10/task/10/children': '',
      '/proc/10/task/11/children': '20 ',
      '/proc/20/status': 'VmRSS:\t2097152 kB\n',
      '/proc/20/task/20/children': '30 10',
      '/proc/30/status': 'VmRSS:\t1024 kB\n',
      '/proc/30/task/30/children': '',
    });
    expect(treeResidentMegabytes(10, proc)).toBe(2149);
  });

  it('counts a child that is gone as nothing, and tells nothing when the first process cannot be read', () => {
    const proc = files({
      '/proc/10/status': 'VmRSS:\t2048 kB\n',
      '/proc/10/task/10/children': '20',
    });
    expect([treeResidentMegabytes(10, proc), treeResidentMegabytes(99, proc)]).toEqual([
      2,
      undefined,
    ]);
  });

  it('skips a thread that ended before its children could be read', () => {
    const proc = files({
      '/proc/10/status': 'VmRSS:\t2048 kB\n',
      '/proc/10/task/10/children': '20',
      '/proc/10/task/11/stat': 'gone',
      '/proc/20/status': 'VmRSS:\t1024 kB\n',
    });
    expect(treeResidentMegabytes(10, proc)).toBe(3);
  });

  it('reads its own process on this machine where /proc exists', () => {
    const size = treeResidentMegabytes(process.pid);
    expect(process.platform !== 'linux' || (size ?? 0) > 0).toBe(true);
  });
});
