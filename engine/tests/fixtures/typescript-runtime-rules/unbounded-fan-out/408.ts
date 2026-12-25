await Promise.all(Array.from({ length: Math.min(8, urls.length) }, () => fetch(urls.pop())));
