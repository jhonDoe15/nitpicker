await Promise.all((await db.select()!.limit(20)).map((item) => fetch(item)));
