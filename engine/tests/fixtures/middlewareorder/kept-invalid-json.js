const express = require('express');
const cors = require('cors');
const app = express();
app.use(express.json());
app.use(cors());
app.use((error, req, res, next) => res.status(400).send('Invalid JSON'));
app.get('/x', async (req, res) => res.end());
