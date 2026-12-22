const PER_LINE_LAYOUT_RULES: ReadonlySet<string> = new Set([
  'FileTabCharacter',
  'Indentation',
  'LineLength',
  'NewlineAtEndOfFile',
  'NewLineAtEndOfFile',
  'RegexpSingleline',
  'RegexpSinglelineJava',
  'TrailingWhitespace',
  'WhitespaceAround',
  'WhitespaceAfter',
  'GenericWhitespace',
  'NoWhitespaceAfter',
  'NoWhitespaceBefore',
  'NoWhitespaceBeforeCaseDefaultColon',
  'OperatorWrap',
  'ParenPad',
  'MethodParamPad',
  'EmptyForInitializerPad',
  'EmptyForIteratorPad',
  'SingleSpaceSeparator',
  'EmptyLineSeparator',
  'SeparatorWrap',
  'TypecastParenPad',
]);

export function isPerLineLayoutRule(rule: string): boolean {
  return PER_LINE_LAYOUT_RULES.has(rule);
}
