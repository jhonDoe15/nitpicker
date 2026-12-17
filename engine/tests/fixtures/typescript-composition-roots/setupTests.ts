process.env.PORT = process.env.DEFAULT;
const { env } = process;
env['HOST'] = 'localhost';
process.env.PORT ??= '80';
