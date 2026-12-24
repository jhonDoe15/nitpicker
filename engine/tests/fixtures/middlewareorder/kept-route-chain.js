const express = require('express');
const cors = require('cors');
const app = express();
app.route('/users').get(async (req, res, next) => next(new Error()));
app.use((error, req, res, next) => res.status(500).end());
app.get('*', async (req, res) => res.end());
