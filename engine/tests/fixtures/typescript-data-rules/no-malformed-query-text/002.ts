let where = ' WHERE 1 = 1'; if (group) { where += ' AND group_id LIKE ?'; params.push(group); }
