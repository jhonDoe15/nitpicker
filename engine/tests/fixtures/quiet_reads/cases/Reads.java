import java.util.HashSet;
import java.util.Set;
import java.util.function.Supplier;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.transaction.annotation.Transactional;

@Transactional
public class Reads {
    private JdbcTemplate jdbc;
    private Ledger ledger;
    private RowMapper<Entry> mapper;

    public Entry rowsThroughOwnCode(String name) {
        try {
            return jdbc.queryForObject("sql", (rows, row) -> {
                Entry entry = new Entry();
                entry.setName(rows.getString("name"));
                entry.setValues(values(rows.getLong("id")));
                return entry;
            }, name);
        } catch (EmptyResultDataAccessException e) { // quiet
            return null;
        }
    }

    public Set<String> values(long id) {
        try {
            return Queries.values(jdbc, "sql", id);
        } catch (EmptyResultDataAccessException e) { // quiet
            return new HashSet<>();
        }
    }

    public Entry rowsThroughAnotherBean(String name) {
        try {
            return jdbc.queryForObject("sql", (rows, row) -> ledger.record(name), name);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public void helperThatWrites(long id) {
        try {
            Queries.load(ledger, id);
        } catch (EmptyResultDataAccessException e) {
            return;
        }
    }

    public Entry mapperFromElsewhere(String name) {
        try {
            return jdbc.queryForObject("sql", mapper, name);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Entry givenFunction(Supplier<Entry> load) {
        try {
            return load.get();
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public void update(String name) {
        try {
            jdbc.update("sql", name);
        } catch (EmptyResultDataAccessException e) {
            return;
        }
    }

    public void anyFailure(long id) {
        try {
            Queries.values(jdbc, "sql", id);
        } catch (RuntimeException e) {
            return;
        }
    }

    public void closesAProjectType(Session session) {
        try (AutoCloseable open = session) {
            jdbc.queryForObject("sql", (rows, row) -> "", 1);
        } catch (EmptyResultDataAccessException e) {
            return;
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    public Entry mapperMadeBefore(String name) {
        RowMapper<Entry> writing = (rows, row) -> ledger.record(name);
        try {
            return jdbc.queryForObject("sql", writing, name);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Entry harmlessMapperMadeBefore(String name) {
        RowMapper<Entry> reading = (rows, row) -> new Entry();
        try {
            return jdbc.queryForObject("sql", reading, name);
        } catch (EmptyResultDataAccessException e) { // quiet
            return null;
        }
    }
}
