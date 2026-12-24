const express = require('express');
const app = express();

app.use((error, req, res, next) => res.status(500).end());
app.use((err, req, res) => res.status(500).end());
app.post('/users', (req, res) => res.json({ ok: req.body }));
app.use(express.json());
