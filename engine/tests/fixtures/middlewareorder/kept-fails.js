const express = require('express');
const app = express();

app.use((req, res, next) => next(new Error()));
app.use((error, req, res, next) => res.status(500).end());
app.get('/x', async (req, res) => res.end());
