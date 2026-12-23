import java.sql.ResultSet;
import java.sql.SQLException;
import static org.assertj.core.api.Assertions.assertThat;

class Described {
    void read(ResultSet rows) throws SQLException {
        assertThat(rows.next()).as("first row").isTrue();
        assertThat(rows.next()).describedAs("second row").isFalse();
        assertThat(rows.next()).as("row").withFailMessage("none").isEqualTo(true);
        assertThat(rows.next()).as("unchecked");
    }
}
