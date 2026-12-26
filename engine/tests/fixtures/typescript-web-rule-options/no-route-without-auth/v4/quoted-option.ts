import fastify from 'fastify';
const app = fastify();
app.get('/o', { 'preHandler': requireAuth }, h);
app.get('/p', { 'preHandler': limiter, 'config': requireAuth }, h);
