import java.sql.ResultSet;
import java.sql.SQLException;
import static org.junit.Assert.*;
import static org.assertj.core.api.Assertions.assertThat;

class Rows {
    void read(ResultSet rows) throws SQLException {
        assertTrue(rows.next());
        assertFalse(rows.next());
        assertThat(rows.next()).isTrue();
        assertThat(rows.previous()).isFalse();
        assertEquals(true, rows.first());
        rows.next();
        System.out.println(rows.next());
        ignore(rows.next());
        assertTrue(ignore(rows.next()));
        assertThat(rows.next());
    }

    boolean ignore(boolean value) {
        return true;
    }
}
