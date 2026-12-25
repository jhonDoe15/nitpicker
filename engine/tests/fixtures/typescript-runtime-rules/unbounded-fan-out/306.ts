const orders = await repository.createQueryBuilder("o").where("o.open").take(50).getMany();
await Promise.all(orders.map((item) => fetch(item)));
