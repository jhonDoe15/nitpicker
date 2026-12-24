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

const MESSAGE =
  'Module `shop::service` is a shallow module: its exported interface has 6 members (a cost ' +
  'of 14, one per member plus one per parameter) and only 7 statements stand behind it (0.5 ' +
  'per unit of cost). 6 of its 6 method bodies are one statement or less, and 5 hand their ' +
  'parameters on unchanged, so callers learn an interface as large as the code it hides. ' +
  'Merge the layer into the one it forwards to, or move the work its callers do around these ' +
  'calls behind it. If this is intended, add ' +
  '{"rule":"shallow-module","paths":["src/service.rs"],"reason":"..."} to "exceptions" in ' +
  'nitpicker.config.json.';

const REPEATED_MESSAGE =
  '2 decisions over Method treat `Card` and `Paypal` as one case: src/lib.rs:4, ' +
  'src/service.rs:4. That grouping is a rule of its own: online already answers it next to ' +
  'Method; call it from the other places. If this is intended, add ' +
  '{"rule":"repeated-policy-decision","paths":["src/lib.rs"],"reason":"..."} to "exceptions" in ' +
  'nitpicker.config.json.';

describe('rustDepthFindings', () => {
  it('reports a shallow Rust module as a report-only structure finding', () => {
    const [finding, ...rest] = rustDepthFindings({ depth: [ROW] }, [SERVICE], {});
    expect(rest).toEqual([]);
    expect(finding).toEqual({
      tool: 'structure',
      rule: 'shallow-module',
      path: 'src/service.rs',
      identity: 'shallow-module:shop::service',
      message: MESSAGE,
      classification: 'descriptive',
      symbol: 'shop::service',
      location: { line: 3 },
    });
  });

  it('reports enum variants grouped the same way in two files', () => {
    const lib: RustSource = { path: 'src/lib.rs', text: '', test: false, testLines: [] };
    const type = {
      id: 'shop::Method',
      file: lib.path,
      name: 'Method',
      line: 1,
      kind: 'enum',
      exported: true,
      cases: ['Card', 'Cash', 'Paypal'],
    };
    const decision = { subject: type.id, groups: [['Card', 'Paypal']], line: 4 };
    const callables = [SERVICE, lib].map(({ path }) => ({
      id: path,
      file: path,
      name: 'online',
      line: 3,
      kind: 'function',
      exported: false,
      decisions: [decision],
    }));
    const report = { design: { types: [type], callables } };
    const [finding, ...rest] = rustDepthFindings(report, [SERVICE, lib], {});
    expect(rest).toEqual([]);
    expect(finding).toEqual({
      tool: 'structure',
      rule: 'repeated-policy-decision',
      path: lib.path,
      identity: 'shop::Method|Card,Paypal',
      message: REPEATED_MESSAGE,
      classification: 'descriptive',
      location: { line: 1 },
    });
  });

  it('leaves out a module the project lists as an exception, and a report without rows', () => {
    const exceptions = [{ rule: 'shallow-module', paths: [SERVICE.path], reason: 'facade' }];
    expect(rustDepthFindings({ depth: [ROW] }, [SERVICE], { exceptions })).toEqual([]);
    expect(rustDepthFindings({}, [SERVICE], {})).toEqual([]);
  });

  it('reports a condition written in two files, unless the project lists it as an exception', () => {
    const row = {
      file: SERVICE.path,
      rule: 'repeated-condition',
      line: 7,
      column: 5,
      message: '`a.on() || a.off()` decides the same thing.',
      data: { subject: 'shop::Cache a.on() || a.off()' },
    };
    const [finding, ...rest] = rustDepthFindings({ repeats: [row] }, [SERVICE], {});
    expect(rest).toEqual([]);
    expect(finding).toMatchObject({
      tool: 'structure',
      rule: 'repeated-condition',
      path: SERVICE.path,
      classification: 'descriptive',
      location: { line: 7 },
    });
    const exceptions = [{ rule: row.rule, paths: [SERVICE.path], reason: 'two owners' }];
    expect(rustDepthFindings({ repeats: [row] }, [SERVICE], { exceptions })).toEqual([]);
  });
});
