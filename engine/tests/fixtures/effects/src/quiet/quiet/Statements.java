package quiet;

import java.util.ArrayList;
import java.util.List;
import org.jooq.DSLContext;
import org.jooq.Query;

/** Building a jOOQ query is not running it. */
public class Statements {
    private final DSLContext dsl;

    public Statements(DSLContext dsl) {
        this.dsl = dsl;
    }

    public void collected(List<Note> all) {
        List<Query> queries = new ArrayList<>();
        for (Note note : all) {
            queries.add(dsl.insertInto("note").values(note.id, note.text));
        }
        dsl.batch(queries).execute();
    }

    public void prepared(List<String> tables) {
        for (String table : tables) {
            dsl.selectFrom(table).fetchSize(100);
        }
    }

    public void insertedEach(List<Note> all) {
        for (Note note : all) {
            dsl.insertInto("note").values(note.id).execute();
        }
    }

    public void readEach(List<String> tables) {
        for (String table : tables) {
            dsl.selectFrom(table).fetch();
        }
    }

    public void batchedEach(List<String> statements) {
        for (String statement : statements) {
            dsl.batched(() -> { });
        }
    }

    public void rawEach(List<String> statements) {
        for (String statement : statements) {
            dsl.execute(statement);
        }
    }
}
