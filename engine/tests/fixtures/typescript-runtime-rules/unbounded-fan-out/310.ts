const hosts = process.env.HOSTS.split(",");
await Promise.all(hosts.map((item) => fetch(item)));
