await Promise.all((await store.find({ take: 5 }).flatMap((row) => row.lines)).map((item) => fetch(item)));
