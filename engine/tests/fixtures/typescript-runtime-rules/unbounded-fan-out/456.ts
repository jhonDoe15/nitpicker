await Promise.all(lodash.take(urls, count).map((item) => fetch(item)));
