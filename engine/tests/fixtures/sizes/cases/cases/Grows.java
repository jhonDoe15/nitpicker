package cases;

import jakarta.persistence.EntityManager;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;
import org.springframework.jdbc.core.JdbcOperations;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcOperations;
import org.springframework.web.bind.annotation.RequestBody;

public final class Grows {
    public record Lines(List<String> lines) {}

    private final Orders orders;
    private final EntityManager entities;
    private final Path file;

    private final JdbcOperations rows;
    private final NamedParameterJdbcOperations named;

    public Grows(Orders orders, EntityManager entities, Path file, JdbcOperations rows,
            NamedParameterJdbcOperations named) {
        this.rows = rows;
        this.named = named;
        this.orders = orders;
        this.entities = entities;
        this.file = file;
    }

    public List<String> everything() {
        return orders.findAll();
    }

    public List<String> byOwner() {
        return orders.findByOwner("a");
    }

    public List<String> byIds(@RequestBody List<Integer> ids) {
        return orders.findAllById(ids);
    }

    public List<String> looped() {
        List<String> found = new ArrayList<>();
        for (String order : orders.findAll()) {
            found.add(order.trim());
        }
        return found;
    }

    public List<String> indexed() {
        List<String> all = orders.findAll();
        List<String> found = new ArrayList<>();
        for (int at = 0; at < all.size(); at++) {
            found.add(all.get(at));
        }
        return found;
    }

    public List<String> eachAdded() {
        List<String> found = new ArrayList<>();
        orders.findAll().forEach(order -> found.add(order));
        return found;
    }

    public List<String> appendedWhole() {
        List<String> found = new ArrayList<>(List.of("header"));
        found.addAll(orders.findAll());
        return found;
    }

    public List<String> mapped() {
        return orders.findAll().stream().map(String::trim).collect(Collectors.toList());
    }

    public List<String> fromHelper() {
        return helper();
    }

    private List<String> helper() {
        return orders.findAll();
    }

    public List<String> throughParameter() {
        return trimmed(orders.findAll());
    }

    private List<String> trimmed(List<String> all) {
        return all.stream().map(String::trim).toList();
    }

    public List<String> body(@RequestBody List<String> sent) {
        return sent;
    }

    public List<String> bodyGetter(@RequestBody Lines sent) {
        return sent.lines();
    }

    public List<?> queried() {
        return entities.createQuery("select o from Order o").getResultList();
    }

    public List<String> plainSql() {
        return rows.queryForList("select name from orders");
    }

    public List<String> namedSql() {
        return named.queryForList("select name from orders");
    }

    public void stored() {
        orders.saveAll(orders.findAll());
    }

    public List<String> read() throws IOException {
        return Files.readAllLines(file);
    }
}
