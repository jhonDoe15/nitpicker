const express = require('express');
const app = express();

loaders.init({ app });
app.post('/x', (req, res) => res.json(req.body));
app.use(express.json());
