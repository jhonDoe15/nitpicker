import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class ChosenTest {
    @Test
    void readsNumbers() {
        int at = 2;
        assertEquals(1, switch (at) { case 1 -> 1; default -> 2; });
    }

    @Test
    void readsMixedNumbers() {
        int at = 2;
        assertEquals(switch (at) { case 1 -> 1L; default -> 2; }, 1L);
    }

    @Test
    void readsBoxes() {
        int at = 2;
        assertEquals(1, switch (at) { case 1 -> Integer.valueOf(1); default -> Integer.valueOf(2); });
    }

    @Test
    void readsAnAnswer() {
        int at = 2;
        assertTrue(switch (at) { case 1 -> true; default -> at > 3; });
    }

    @Test
    void mixesABoxAndANumber() {
        Integer one = 1;
        assertEquals(one > 1 ? one : null, 1);
        assertEquals(1, one > 1 ? null : 1);
    }
}
