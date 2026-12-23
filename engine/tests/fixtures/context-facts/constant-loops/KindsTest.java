import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotNull;

import java.util.Arrays;
import java.util.List;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

class KindsTest {
    enum Kind { A, B }

    static class Table {
        List<String> values() {
            return List.of();
        }
    }

    @Test
    void everyConstant() {
        for (Kind kind : Kind.values()) {
            assertNotNull(kind.name());
        }
        Arrays.stream(Kind.values()).forEach(kind -> assertNotNull(kind));
        Stream.of(Kind.values()).map(Kind::name).count();
        Arrays.stream(Kind.values()).forEach(kind -> assertNotNull(kind.name()));
    }

    @Test
    void sizedRows(Table table) {
        List<String> rows = table.values();
        assertEquals(3, rows.size());
        for (String row : rows) {
            assertNotNull(row);
        }
    }

    @Test
    void uncheckedRows(Table table) {
        for (String row : table.values()) {
            assertNotNull(row);
        }
    }
}
