const express = require('express');
const app = express();

app.use(express.json());
app.use((error, req, res, next) => res.status(400).send('bad json'));
app.post('/x', (req, res) => res.json(req.body));
