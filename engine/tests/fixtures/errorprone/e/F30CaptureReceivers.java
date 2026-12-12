package e;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.function.Consumer;
import java.util.stream.Stream;

@CheckReturnValue
class F30CaptureReceivers {
    static class Base {
        Base add(int value) {
            return this;
        }
    }

    static class Sub extends Base {
    }

    List<? extends Base> items;
    List<Base> exact;
    List<List<? extends Base>> nested;
    Map<String, ? extends Base> map;
    Holder holder;

    static class Holder {
        List<? extends Base> inside;
    }

    List<? extends Base> getList() {
        return items;
    }

    List<? super Sub> lower() {
        return null;
    }

    Stream<? extends Base> stream() {
        return items.stream();
    }

    void lambdas(List<? extends Base> param, Optional<? extends Base> maybe, Iterator<? extends Base> it, List<? extends Base>[] arrays) {
        this.items.forEach((var item) -> item.add(1));
        this.items.forEach(item -> item.add(2));
        items.forEach(item -> item.add(3));
        getList().forEach(item -> item.add(4));
        this.getList().forEach(item -> item.add(5));
        stream().forEach(item -> item.add(6));
        param.stream().forEach(item -> item.add(7));
        param.iterator().forEachRemaining(item -> item.add(8));
        it.forEachRemaining(item -> item.add(9));
        map.values().forEach(item -> item.add(10));
        map.forEach((key, item) -> item.add(11));
        nested.get(0).forEach(item -> item.add(12));
        nested.forEach(list -> list.forEach(item -> item.add(13)));
        holder.inside.forEach(item -> item.add(14));
        maybe.ifPresent(item -> item.add(15));
        exact.forEach(item -> item.add(16));
        exact.stream().forEach(item -> item.add(17));
        param.stream().filter(item -> item != null).forEach(item -> item.add(18));
        arrays[0].forEach(item -> item.add(20));
        (param).forEach(item -> item.add(21));
        param.subList(0, 1).forEach(item -> item.add(22));
        Consumer<Base> c = item -> item.add(24);
        param.forEach(c);
        lower().forEach(item -> { });
        param.stream().forEach((var item) -> item.add(25));
    }
}
