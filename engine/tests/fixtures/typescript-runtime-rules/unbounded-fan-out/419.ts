await Promise.all((await store.find({ take: 5 }).then((rows) => rows)).map((item) => fetch(item)));
