import java.util.HashSet;
import java.util.Set;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.jdbc.core.JdbcTemplate;

public final class Queries {
    public static Set<String> values(JdbcTemplate jdbc, String sql, Object item) {
        try {
            return jdbc.query(sql, rows -> {
                Set<String> found = new HashSet<>();
                while (rows.next()) {
                    found.add(rows.getString("value"));
                }
                return found;
            }, item);
        } catch (EmptyResultDataAccessException e) { // quiet
            return new HashSet<>();
        }
    }

    static Entry load(Ledger ledger, long id) {
        return ledger.record("" + id);
    }
}
