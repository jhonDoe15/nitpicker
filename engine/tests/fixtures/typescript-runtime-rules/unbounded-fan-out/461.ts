await Promise.all((await store.find({ take: Number.MAX_SAFE_INTEGER })).map((item) => fetch(item)));
