import { useRuleScripts } from '../../test-support/python-rule-scripts.mts';

const { itOutcomes, describeRules } = useRuleScripts(['per-item-cache-growth'] as const, {
  enabled: process.env['NITPICKER_PYTHON_E2E'] === '1',
});

describeRules('python per-item cache growth', () => {
  itOutcomes('per-item-cache-growth flags a long-lived dict filled once per loop item', [
    [
      'module dict and instance field, read back for the same item only',
      'from collections import defaultdict\n\n_TOKENS = {}\n_SEEN = defaultdict(list)\n\n\ndef lint_all(files):\n    for file in files:\n        _TOKENS[file.path] = tokenize(file.text)\n        lint(file, _TOKENS[file.path])\n\n\nclass Linter:\n    def __init__(self):\n        self.tokens = {}\n\n    def lint_all(self, files):\n        for file in files:\n            self.tokens.setdefault(file.path, tokenize(file.text))\n            lint(file, self.tokens.get(file.path))\n',
      [
        'per-item-cache-growth:9 _TOKENS',
        'per-item-cache-growth:19 self.tokens',
      ],
    ],
    [
      'allows a cache read elsewhere, an eviction, a returned cache, a literal loop and a local',
      '_RESULT = {}\n_EVICTED = {}\n_SHARED = {}\n_FIXED = {}\n\n\ndef lookup(path):\n    return _RESULT.get(path)\n\n\ndef fill(files):\n    for file in files:\n        _RESULT[file.path] = tokenize(file.text)\n        lint(file, _RESULT[file.path])\n\n\ndef evict(files):\n    for file in files:\n        _EVICTED[file.path] = tokenize(file.text)\n        lint(file, _EVICTED[file.path])\n        _EVICTED.pop(file.path)\n\n\ndef reread(files):\n    for file in files:\n        _SHARED[file.path] = tokenize(file.text)\n    return _SHARED\n\n\ndef fixed():\n    for name in ("a", "b"):\n        _FIXED[name] = tokenize(name)\n        lint(name, _FIXED[name])\n\n\ndef local(files):\n    tokens = {}\n    for file in files:\n        tokens[file.path] = tokenize(file.text)\n        lint(file, tokens[file.path])\n',
      [],
    ],
  ]);
});
