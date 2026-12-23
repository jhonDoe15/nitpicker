package cases;

import jakarta.persistence.EntityManager;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.springframework.jdbc.core.JdbcOperations;

public final class Stays {
    enum Status { OPEN, PAID, SENT }

    private static final List<String> NAMES = List.of("a", "b");

    private final Orders orders;
    private final EntityManager entities;

    private final JdbcOperations rows;

    public Stays(Orders orders, EntityManager entities, JdbcOperations rows) {
        this.rows = rows;
        this.orders = orders;
        this.entities = entities;
    }

    public List<String> literal() {
        return List.of("a", "b", "c");
    }

    public List<String> array() {
        return Arrays.asList("a", "b");
    }

    public Status[] statuses() {
        return Status.values();
    }

    public List<String> constant() {
        return NAMES;
    }

    public List<String> top() {
        return orders.findTop3ByOwner("a");
    }

    public List<String> limited() {
        return orders.findAll().stream().limit(5).toList();
    }

    public List<String> cut() {
        return orders.findAll().subList(0, 2);
    }

    public List<?> capped() {
        return entities.createQuery("select o from Order o").setMaxResults(4).getResultList();
    }

    public List<?> cappedApart() {
        var query = entities.createQuery("select o from Order o");
        query.setMaxResults(4);
        return query.getResultList();
    }

    public List<String> limitedSql() {
        return rows.queryForList("select name from orders limit 3");
    }

    public void stored() {
        orders.saveAll(List.of("a"));
    }

    public List<String> copied() {
        return new ArrayList<>(literal());
    }
}
