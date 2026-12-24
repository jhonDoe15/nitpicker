package n;

import java.io.IOException;
import java.io.StringReader;
import java.lang.invoke.MethodHandle;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

class Vars {
    int plain() {
        var x = "a";
        return x.length();
    }

    void raw(List raw) {
        var all = raw;
        all.add("x");
        List<String> named = all;
        var made = new ArrayList();
        made.add(1);
        take(made);
        for (var one : raw) {
            one.toString();
        }
    }

    void take(List<String> names) {}

    void loops(Map<String, Integer> sizes) {
        for (var entry : sizes.entrySet()) {
            entry.getKey().length();
        }
        try (var in = new StringReader("a")) {
            in.read();
        } catch (IOException problem) {
            var text = problem.getMessage();
            text.length();
        }
    }

    <E> List<E> handle(MethodHandle handle, Object value) throws Throwable {
        var cast = (List<E>) value;
        Object kept = (Object) handle.invoke(value);
        return (List<E>) handle.invokeExact(cast);
    }
}
