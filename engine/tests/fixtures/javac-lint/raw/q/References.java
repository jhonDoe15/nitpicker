package q;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Predicate;
import java.util.function.Supplier;

public class References {
    static boolean empty(Predicate<List> test) {
        return test.test(null);
    }

    boolean referenced() {
        return empty(List::isEmpty);
    }

    Supplier<?> created() {
        return ArrayList::new;
    }
}
