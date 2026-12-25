import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.function.Consumer;
import java.util.function.Function;
import java.util.function.Supplier;
import java.util.stream.Stream;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.jdbc.core.JdbcTemplate;

public class Hidden {
    private JdbcTemplate jdbc;
    private Ledger ledger;
    private Consumer<String> consumer;
    private Function<String, Entry> function;
    private Comparator<String> order;
    private Iterator<Entry> entries;
    private Supplier<Entry> supplier;
    private List<Entry> view;

    public void eachItem(List<String> names) {
        try {
            names.forEach(consumer);
        } catch (EmptyResultDataAccessException e) {
            return;
        }
    }

    public Object mapped(Optional<String> name) {
        try {
            return name.map(function);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Object streamBuiltBefore(List<String> names) {
        Stream<Entry> found = names.stream().map(name -> ledger.record(name));
        try {
            return found.count();
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Object computed(String name) {
        Map<String, Entry> found = new HashMap<>();
        try {
            return found.computeIfAbsent(name, function);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public void sorted() {
        List<String> names = new ArrayList<>();
        try {
            names.sort(order);
        } catch (EmptyResultDataAccessException e) {
            return;
        }
    }

    public Object next() {
        try {
            return entries.next();
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Object supplied() {
        try {
            return supplier.get();
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Object lazyView() {
        try {
            return view.get(0);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Object copiedView() {
        try {
            return new ArrayList<>(view);
        } catch (EmptyResultDataAccessException e) {
            return null;
        }
    }

    public Object ownList(String name) {
        List<String> names = new ArrayList<>();
        try {
            names.add(jdbc.queryForObject("sql", (rows, row) -> rows.getString("name"), name));
            return names;
        } catch (EmptyResultDataAccessException e) { // quiet
            return null;
        }
    }

    public Object twoCatchesOnOneLine(String name) {
        try {
            return jdbc.queryForObject("sql", (rows, row) -> "", name);
        } catch (EmptyResultDataAccessException e) { return null; } catch (RuntimeException e) { return null; }
    }
}
