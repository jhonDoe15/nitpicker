function f() { let where = ''; if (group) { where += ' AND group_id LIKE '; params.push(group); } return where; }
