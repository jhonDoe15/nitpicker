await Promise.all(Array.from({ length: Math.min(urls.length, others.length) }, () => fetch(urls.pop())));
