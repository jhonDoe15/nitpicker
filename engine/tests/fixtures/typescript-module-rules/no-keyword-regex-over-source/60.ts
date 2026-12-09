class A { count(source) { return source.match(/\bcase\b/g); } }
new A().count(text);