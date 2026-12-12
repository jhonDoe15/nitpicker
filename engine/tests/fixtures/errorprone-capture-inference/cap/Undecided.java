package cap;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;

@CheckReturnValue
class Undecided {
    static class Base {
        Base add(int value) {
            return this;
        }
    }

    void references(List<? extends Base> p) {
        p.stream().map(Optional::of).forEach(o -> o.get().add(1));
    }
}
