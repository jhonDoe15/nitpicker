const count = (source) => source.match(/\bcase\b/g);
const n = count(blankComments(text));