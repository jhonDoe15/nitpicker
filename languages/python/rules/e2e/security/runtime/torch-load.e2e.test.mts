import { expect, it } from 'vitest';
import { pythonLines, ruleLine, useScripts } from '../../../test-support/python-rule-scripts.mts';

const { findingsOf, describeRules } = useScripts({
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
});

const LOADS = pythonLines(
  'import dill',
  'import torch',
  'from settings import OPTIONS',
  '',
  'NONE = None',
  '',
  '',
  'def f(path, flag, options):',
  '    torch.load(path)',
  '    torch.load(path, weights_only=None)',
  '    torch.load(path, weights_only=NONE)',
  '    torch.load(path, pickle_module=None)',
  '    torch.load(path, weights_only=False)',
  '    torch.load(path, weights_only=flag)',
  '    torch.load(path, pickle_module=dill)',
  '    torch.load(path, "cpu", dill)',
  '    torch.load(path, **options)',
  '    torch.load(path, **OPTIONS)',
  '    torch.load(path, "cpu", None, **OPTIONS)',
  '    torch.load(path, None, dill, **OPTIONS)',
  '    torch.load(path, pickle_module=dill if flag else None)',
  '    torch.load(path, *options)',
  '    torch.load(path, "cpu", *options)',
  '    return torch.load(path, weights_only=True)',
);
const ON_EVERY_VERSION = [13, 14, 15, 16, 20, 21];
const BELOW_2_6 = [9, 10, 11, 12, ...ON_EVERY_VERSION, 22, 23];
const found = ruleLine('unsafe-deserialization mod.py');

describeRules('unsafe-deserialization: what torch.load does by default', () => {
  it.each([
    ['torch==2.5.1', BELOW_2_6],
    ['torch>=2.1,<2.6', BELOW_2_6],
    ['torch==2.6.0', ON_EVERY_VERSION],
    ['torch>=2.6', ON_EVERY_VERSION],
    ['torch>=2.0', ON_EVERY_VERSION],
    ['numpy', ON_EVERY_VERSION],
  ])('with %s', (requirement, lines) => {
    const files = { 'mod.py': LOADS, 'requirements.txt': `${requirement}\n` };
    const torchLoads = findingsOf(files).filter((line) => line.endsWith('torch.load'));
    expect(torchLoads).toEqual(lines.map((line) => found(line, 'torch.load')));
  });
});
