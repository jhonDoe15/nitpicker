const spec = { length: urls.length }; await Promise.all(Array.from(spec).map(() => fetch(url)));
