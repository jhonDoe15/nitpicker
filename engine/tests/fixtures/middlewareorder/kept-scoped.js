const express = require('express');
const app = express();

app.use('/api', express.json());
app.post('/api/x', (req, res) => res.json(req.body));
app.use(express.json());
