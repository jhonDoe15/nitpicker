package w;

import java.util.List;

public class OtherUses<U> {
    void use(Uses<U> uses, List<U> all) {
        var result = uses.get();
        var first = Uses.first(all);
        var copied = List.of(all.get(0));
    }
}
