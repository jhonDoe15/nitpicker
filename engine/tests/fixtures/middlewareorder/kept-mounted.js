const express = require('express');
const cors = require('cors');
const app = express();
const api = express.Router();
api.get('/u', async (req, res) => res.end());
app.use(api);
app.use((error, req, res, next) => res.status(500).end());
app.get('*', async (req, res) => res.end());
