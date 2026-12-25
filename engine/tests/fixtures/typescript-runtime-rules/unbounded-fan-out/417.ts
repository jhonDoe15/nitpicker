await Promise.all((await db.select().from(orders).limit(20)).map((item) => fetch(item)));
