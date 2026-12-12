const o = { count(source) { return source.match(/\bcase\b/g); } };
o.count(stripComments(x));