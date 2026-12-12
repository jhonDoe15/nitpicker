const o = { count: (source) => source.match(/\bcase\b/g) };
o.count(text);