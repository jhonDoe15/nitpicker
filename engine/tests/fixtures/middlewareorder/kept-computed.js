const express = require('express');
const app = express();

app['use'](express.json());
app.post('/x', (req, res) => res.json(req.body));
