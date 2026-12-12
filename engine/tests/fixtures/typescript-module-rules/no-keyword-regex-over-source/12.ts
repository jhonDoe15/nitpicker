function count(source) { return source.match(/\bcase\b/g); }
const a = count(stripComments(x));
const b = count(maskStrings(y));