import static org.junit.jupiter.api.Assertions.assertDoesNotThrow;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.EnumSet;
import java.util.List;
import org.junit.jupiter.api.Test;

class InferredTest {
    enum Light { RED, GREEN }

    static <E extends Enum<E>> long count(Class<E> type, Iterable<? extends E> values) {
        return type.getModifiers();
    }

    static <E extends Enum<E>> boolean has(Class<E> type, Iterable<? extends E> values) {
        return values.iterator().hasNext();
    }

    @Test
    void comparesAnInferredCount() {
        assertEquals(1L, count(Light.class, EnumSet.of(Light.RED)));
    }

    @Test
    void checksAnInferredAnswer() {
        assertTrue(has(Light.class, EnumSet.of(Light.RED)));
    }

    @Test
    void checksTheResultOfALambda() {
        List<Light> lights = List.of(Light.RED);
        assertTrue(assertDoesNotThrow(() -> lights.contains(Light.RED)));
    }

    @Test
    void checksPlainAnswers() {
        assertTrue(Light.RED.name().isEmpty());
    }
}
