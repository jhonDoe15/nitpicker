package u;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import java.util.function.Function;
import java.util.stream.Collectors;

public class Clean<T extends Comparable<T>> {
    private final List<T> items = new ArrayList<>();
    private final Map<String, List<T>> groups = new HashMap<>();

    public void add(T item) {
        items.add(item);
        groups.computeIfAbsent(String.valueOf(item), key -> new ArrayList<>()).add(item);
    }

    public List<T> sorted() {
        List<T> copy = new ArrayList<>(items);
        Collections.sort(copy);
        return copy;
    }

    public Map<Integer, List<String>> byLength(List<String> words) {
        return words.stream().collect(Collectors.groupingBy(String::length));
    }

    public Optional<T> first() {
        return items.stream().findFirst();
    }

    public <R> List<R> map(Function<? super T, ? extends R> mapper) {
        List<R> out = new ArrayList<>();
        for (T item : items) {
            out.add(mapper.apply(item));
        }
        return out;
    }

    @Override
    public boolean equals(Object other) {
        if (other == null || getClass() != other.getClass()) {
            return false;
        }
        return Objects.equals(items, ((Clean<?>) other).items);
    }

    @Override
    public int hashCode() {
        return Objects.hash(items, groups.size());
    }

    public String describe() {
        return getClass().getSimpleName() + items.size();
    }

    public Runnable task() {
        return new Runnable() {
            @Override
            public void run() {
                items.clear();
            }
        };
    }
}
