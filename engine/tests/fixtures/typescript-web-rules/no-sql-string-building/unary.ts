db.query(`select * from t where a = ${~x}`);
db.query(`select * from t where a = ${void x}`);
db.query(`select * from t where a = ${delete x.y}`);
db.query(`select * from t where a = ${-x}`);
db.query(`select * from t where a = ${!x}`);
db.query(`select * from t where a = ${typeof x}`);
db.query(`select * from t where a = ${x}`);
