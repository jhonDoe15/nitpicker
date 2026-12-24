package f;

import java.util.ArrayList;
import java.util.List;
import lombok.*;
import lombok.experimental.*;

class Lazy {
    @Getter(lazy = true) private final List cached = new ArrayList((List<String>) null);
    @Getter(lazy = true) private final String text = (String) new Thread("a").getName().concat("" + Thread.currentThread().getId());
}
class Delegating { @lombok.experimental.Delegate private final Iterable<String> inner = List.of(); }
