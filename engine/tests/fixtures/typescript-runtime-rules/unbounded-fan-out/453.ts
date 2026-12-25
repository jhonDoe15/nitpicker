await Promise.all((await store.find({ take: undefined })).map((item) => fetch(item)));
