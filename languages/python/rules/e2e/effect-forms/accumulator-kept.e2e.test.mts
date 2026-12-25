import { useScripts, pythonLines as code } from '../../test-support/python-rule-scripts.mts';

const { itOutcomes, describeRules } = useScripts({
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
  hidden: [],
});

const REPORTED = ['accumulator-copy:5 path|(*path, ...)|loop'];
const keeping = (...body: readonly string[]) =>
  code(
    'def f(items, table, frames, last):',
    '    path = ()',
    '    for item in items:',
    '        frame = item.frame',
    '        path = (*path, item)',
    ...body.map((line) => `        ${line}`),
    '    return path, frames',
  );

describeRules('accumulator-copy where each step is the result', () => {
  itOutcomes('leaves an accumulator alone whose every step is kept', [
    ['in a list', keeping('frames.append(path)'), []],
    ['in an object in a list', keeping('frames.append(Frame(item, before=path))'), []],
    ['in an object with a name', keeping('kept = Frame(path)', 'frames.append((item, kept))'), []],
    ['in one branch', keeping('if item.ok:', '    frames.append([item, path])'), []],
    ['under a key of the item', keeping('table[item.key] = path'), []],
    ['on an object of the pass', keeping('frame.path = path'), []],
    ['given out', keeping('yield path'), []],
    ['added to a list', keeping('frames += [path]'), []],
    ['in a list that is kept', keeping('row = []', 'row.append(path)', 'frames.append(row)'), []],
  ]);

  itOutcomes('still reports an accumulator of which only the last value lives on', [
    ['kept in one pass', keeping('if item == last:', '    frames.append(path)'), REPORTED],
    [
      'kept after a skip',
      keeping('if item != last:', '    continue', 'frames.append(path)'),
      REPORTED,
    ],
    ['in a list of the pass', keeping('row = []', 'row.append(path)', 'send(row)'), REPORTED],
    ['in a list that is emptied', keeping('frames.append(path)', 'frames.clear()'), REPORTED],
    ['read in the pass', keeping('print(path)'), REPORTED],
    ['measured', keeping('frames.append(len(path))'), REPORTED],
    ['copied by the reader', keeping('frames.append(list(path))'), REPORTED],
    ['stored in one place', keeping('last.path = path'), REPORTED],
    ['stored under one key', keeping('table["last"] = path'), REPORTED],
    ['in an object nobody keeps', keeping('frame = Frame(path)', 'frame.check()'), REPORTED],
    ['in an error', keeping('if item.bad:', '    raise Broken(path)'), REPORTED],
    ['tested', keeping('frames.append(1 if path else 2)'), REPORTED],
    [
      'kept as the loop ends',
      keeping('if item.last:', '    frames.append(path)', '    break'),
      REPORTED,
    ],
  ]);
});
