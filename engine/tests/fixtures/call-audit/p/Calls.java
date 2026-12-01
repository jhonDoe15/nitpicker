package p;

import static java.lang.Math.max;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

public class Calls {
    static <T> T first(List<T> items) {
        return items.get(0);
    }

    static int total(int... values) {
        return values.length;
    }

    void run() {
        System.out.println(1);
        System.out.println((Object) "text");
        System.out.println("text");
        List<String> names = new ArrayList<>();
        names.add("a");
        String head = first(names);
        int sum = total(1, 2, 3);
        int largest = max(sum, 4);
        Runnable task = () -> System.out.println(largest);
        task.run();
        Object anonymous = new Object() {
            @Override
            public String toString() {
                return head.trim();
            }
        };
        String chained = names
                .stream()
                .findFirst()
                .orElse("none");
        Collections.sort(names);
        Helper.make();
    }
}
