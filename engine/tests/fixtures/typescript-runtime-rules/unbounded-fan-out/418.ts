await Promise.all((await store.find({ take: 5 })).filter(Boolean).map((item) => fetch(item)));
