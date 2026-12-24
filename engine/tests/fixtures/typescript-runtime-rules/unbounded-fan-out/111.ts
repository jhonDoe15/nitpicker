const URLS = ["a", "b"]; await Promise.all(Array.from(URLS).map((url) => fetch(url)));
