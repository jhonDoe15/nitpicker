await Promise.all((await store.find({ where: { limit: 5 } })).map((item) => fetch(item)));
