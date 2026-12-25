use super::{io, io_with};
use crate::rust::rules::per_item::io::IoInLoop;
use crate::rust::rules::per_item::tests::run;

#[test]
fn reports_keyed_reads_row_inserts_and_keyed_changes() {
    let text = "
async fn all(pool: &P, ids: &[i64]) -> Result<()> {
    for id in ids {
        sqlx::query(\"select * from users where id = $1\").bind(id).fetch_one(pool).await?;
        sqlx::query!(\"INSERT INTO seen (id) VALUES ($1)\", id).execute(pool).await?;
        sqlx::query(r#\"delete from seen where id = $1\"#).bind(id).execute(pool).await.unwrap();
        sqlx::query(\"update accounts set told = true where id = $1\").bind(id).execute(pool).await?;
        let found = sqlx::query_as::<_, User>(\"select * from users where id = $1\").bind(id);
        if let Ok(user) = found.fetch_one(pool).await { keep(user); }
    }
    Ok(())
}
";
    assert_eq!(io("direct", text), vec![4, 5, 6, 7, 9]);
}

#[test]
fn reports_diesel_and_postgres() {
    let text = "
use diesel::prelude::*;
const ONE: &str = \"select * from users where id = $1\";
async fn all(client: &tokio_postgres::Client, conn: &mut PgConnection, ids: &[i64]) -> Result<()> {
    for id in ids {
        users::table.filter(users::id.eq(id)).first::<User>(conn)?;
        users::table.find(id).get_result::<User>(conn)?;
        diesel::insert_into(seen::table).values(seen::id.eq(id)).execute(conn)?;
        diesel::delete(seen::table.filter(seen::id.eq(id))).execute(conn)?;
        client.query_one(ONE, &[id]).await?;
        client.execute(\"insert into audit (id) values ($1)\", &[id]).await?;
    }
    Ok(())
}
";
    assert_eq!(io("libraries", text), vec![6, 7, 8, 9, 10, 11]);
}

#[test]
fn reports_a_project_function_given_the_item() {
    let text = "
struct Repo;
impl Repo {
    async fn one(&self, id: i64) -> Result<User> {
        sqlx::query_as(\"select * from users where id = $1\").bind(id).fetch_one(&self.pool).await
    }
    async fn all(&self, ids: &[i64], fixed: i64) -> Result<()> {
        for id in ids {
            self.one(*id).await?;
            crate::a::add(&self.pool, *id).await?;
            self.one(fixed).await?;
        }
        Ok(())
    }
}
async fn add(pool: &P, id: i64) -> Result<()> {
    sqlx::query(\"insert into seen (id) values ($1)\").bind(id).execute(pool).await?;
    Ok(())
}
";
    assert_eq!(io("helpers", text), vec![9, 10]);
}

#[test]
fn reports_beside_other_plain_queries() {
    let text = "
async fn all(tx: &mut T, ids: &[i64]) -> Result<()> {
    for id in ids {
        rename(tx, *id).await?;
        sqlx::query(\"insert into seen (id) values ($1)\").bind(id).execute(&mut *tx).await?;
    }
    for at in 0..ids.len() {
        sqlx::query(\"insert into seen (id) values ($1)\").bind(ids[at]).execute(&mut *tx).await?;
    }
    Ok(())
}
async fn rename(tx: &mut T, id: i64) -> Result<()> {
    sqlx::query(\"update users set name = $1 where id = $2\").bind(name(id)).bind(id).execute(&mut *tx).await?;
    Ok(())
}
";
    assert_eq!(io("beside", text), vec![5, 8]);
}

#[test]
fn a_tests_folder_above_the_crate_does_not_hide_it() {
    let text = "
fn all(conn: &mut PgConnection, ids: &[i64]) {
    for id in ids { users::table.find(id).first::<User>(conn).unwrap(); }
}
";
    let sources = [("src/lib.rs", "mod a;\n"), ("src/a.rs", text)];
    assert_eq!(
        run(&IoInLoop::default(), "examples/demo", "diesel = \"2\"\n", &sources).len(),
        1
    );
}

#[test]
fn a_library_built_for_a_server_as_well_as_sqlite_is_reported() {
    let text = "
fn all(conn: &mut Conn, ids: &[i64]) {
    for id in ids { users::table.find(id).first::<User>(conn).unwrap(); }
}
";
    let both = "diesel = { version = \"2\", features = [\"sqlite\", \"postgres\"] }\n";
    let embedded = "diesel = { version = \"2\", features = [\"sqlite\"] }\n";
    assert_eq!(io_with("both", both, text), vec![3]);
    assert_eq!(io_with("embedded", embedded, text), Vec::<usize>::new());
}

#[test]
fn reports_a_statement_whose_text_is_the_same_on_every_pass() {
    let text = "
async fn all(&self, pool: &P, ids: &[i64]) -> Result<()> {
    for id in ids {
        let sql = format!(\"insert into {} (id) values ($1)\", self.table);
        sqlx::query(&sql).bind(id).execute(pool).await?;
    }
    Ok(())
}
";
    assert_eq!(io("same", text), vec![5]);
}

#[test]
fn reports_a_record_that_saves_its_own_list() {
    let text = "
impl Team {
    async fn insert(&self, tx: &mut T) -> Result<()> {
        sqlx::query(\"insert into teams (id) values ($1)\").bind(self.id).execute(&mut *tx).await?;
        for member in &self.members {
            sqlx::query!(\"insert into members (id) values ($1)\", member).execute(&mut *tx).await?;
        }
        Ok(())
    }
}
impl Builder {
    async fn insert(self, tx: &mut T) -> Result<()> {
        for member in self.members {
            sqlx::query(\"insert into members (id) values ($1)\").bind(member).execute(&mut *tx).await?;
        }
        Ok(())
    }
}
impl Service {
    async fn insert(&self, tx: &mut T) -> Result<()> {
        for worker in &self.workers {
            sqlx::query(\"insert into members (id) values ($1)\").bind(worker).execute(&mut *tx).await?;
        }
        Ok(())
    }
}
";
    assert_eq!(io("record", text), vec![6, 14]);
}
