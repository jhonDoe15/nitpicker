await Promise.all((await config.repository.findAll()).map((item) => fetch(item)));
