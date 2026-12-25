await Promise.all(process.argv.map((item) => fetch(item)));
