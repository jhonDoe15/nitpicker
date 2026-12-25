await Promise.all((config.hosts ?? hosts).map((item) => fetch(item)));
