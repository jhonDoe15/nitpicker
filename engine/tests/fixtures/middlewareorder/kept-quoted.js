const express = require('express');
const app = express();

app.get('/x', (req, res) => res.send('send req.body as JSON')); /* req.body unused */
app.use(express.json());
