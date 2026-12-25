await Promise.all((process.env.HOSTS ?? "").split(",").map((item) => fetch(item)));
