await Promise.all(JSON.parse(process.env.HOSTS).map((item) => fetch(item)));
