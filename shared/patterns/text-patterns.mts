export const LOCAL_DEPENDENCY_SPECIFIER = /^(?:file|link|portal):(?<target>.+)$/u;
export const COMMENT_LINE = /^\s*(?:\/\/|\/\*|\*)/u;
export const CLASS_DECLARATION_NAME = /\bclass\s+(\w+)/gu;
export const IDENTIFIER_WORDS = /[A-Za-z_$][\w$]*/gu;
export const DIFF_SECTION_START = /^(?=diff --git )/mu;
export const LOWER_TO_UPPER_CASE = /([a-z\d])([A-Z])/gu;
export const ACRONYM_TO_WORD = /([A-Z]+)([A-Z][a-z])/gu;
