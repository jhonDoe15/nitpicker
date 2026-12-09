function count(source) { return source.match(/\bcase\b/g); }
const n = count(stripComments(text));