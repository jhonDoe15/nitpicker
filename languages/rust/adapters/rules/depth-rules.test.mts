import { describe, expect, it } from 'vitest';
import { rustDepthFindings } from './depth-rules.mts';
import type { RustSource } from '../rust-types.mts';

const SERVICE: RustSource = { path: 'src/service.rs', text: '', test: false, testLines: [] };

const ROW = {
  package: 'shop::service',
  file: 'src/service.rs',
  line: 3,
  files: 1,
  interfaceMembers: 6,
  interface: 14,
  implementation: 7,
  bodies: 6,
  thinBodies: 6,
  passThroughs: 5,
  depth: 0.5,
  shallow: true,
};

describe('rustDepthFindings', () => {
  it('reports a shallow Rust module as a report-only structure finding', () => {
    const [finding, ...rest] = rustDepthFindings({ depth: [ROW] }, [SERVICE], {});
    expect(rest).toEqual([]);
    expect(finding).toMatchObject({
      tool: 'structure',
      rule: 'shallow-module',
      path: 'src/service.rs',
      identity: 'shallow-module:shop::service',
      classification: 'descriptive',
      location: { line: 3 },
    });
    expect(finding?.message).toContain('Module `shop::service` is a shallow module');
  });

  it('leaves out a module the project lists as an exception, and a report without rows', () => {
    const exceptions = [{ rule: 'shallow-module', paths: [SERVICE.path], reason: 'facade' }];
    expect(rustDepthFindings({ depth: [ROW] }, [SERVICE], { exceptions })).toEqual([]);
    expect(rustDepthFindings({}, [SERVICE], {})).toEqual([]);
  });
});
