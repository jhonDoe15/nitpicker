package kiln;

import java.util.List;
import java.util.function.BiFunction;
import java.util.function.Consumer;

public class Steps {
    static void each(BiFunction<String, Object[], Boolean> task, List<String> names) {
        for (String name : names) {
            task.apply(name, new Object[0]);
        }
    }

    static Consumer<List<String>> whole() {
        return Steps::shiftAllToZB;
    }

    public static void shiftAllToZB(List<String> names) {
        each(Steps::shiftAllToZB, names);
    }

    private static boolean shiftAllToZB(String name, Object... extra) {
        return name.isEmpty();
    }

    static String pick(Spans spans) {
        return spans.spanForQAWindow;
    }

    private record Spans(
            String plain,
            String spanForQAWindow) {
    }
}
