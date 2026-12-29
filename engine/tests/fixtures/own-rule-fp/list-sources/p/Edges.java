package p;

import jakarta.persistence.criteria.Expression;
import jakarta.validation.constraints.Size;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.springframework.data.domain.PageRequest;
import org.springframework.jdbc.core.JdbcTemplate;

public class Edges {
    record Body(@Size(max = 100) List<String> ids) {}

    enum State { NEW, OPEN }

    private final Lookups.Customers customers;
    private final JdbcTemplate jdbc;
    private Body body;

    @Size(max = 10)
    private List<String> picked;

    Edges(Lookups.Customers customers, JdbcTemplate jdbc) {
        this.customers = customers;
        this.jdbc = jdbc;
    }

    void limitedCopies() {
        List<String> ids = body.ids();
        customers.findAllById(ids);
        customers.findAllById(body.ids());
        customers.findAllById(picked);
        var paging = PageRequest.of(0, 10);
        List<String> page = customers.findAll(paging).getContent();
        customers.findAllById(page);
    }

    List<String> grownPage(List<String> more) {
        List<String> ids = new ArrayList<>(customers.findAll(PageRequest.of(0, 10)).getContent());
        ids.addAll(more);
        return customers.findAllById(ids); // reported
    }

    Object enumValues(Expression<String> state) {
        List<String> names = new ArrayList<>();
        for (State each : State.values()) {
            names.add(each.name());
        }
        return state.in(names);
    }

    Object notEnumValues(Expression<String> state, List<String> more) {
        List<String> names = new ArrayList<>();
        for (State each : State.values()) {
            for (String one : more) {
                names.add(one);
            }
        }
        return state.in(names); // reported
    }

    List<String> formatted(List<String> ids) {
        String marks = String.join(",", Collections.nCopies(ids.size(), "?")); // reported
        return jdbc.queryForList("select name from customer where id in (%s)".formatted(marks), String.class);
    }

    String appended(List<String> ids) {
        StringBuilder text = new StringBuilder("select name from customer where id in (");
        text.append(String.join(",", Collections.nCopies(ids.size(), "?"))); // reported
        return text.append(")").toString();
    }

    void parts(List<String> ids) {
        Lists.partition(ids, 100).forEach(this::one);
        Lists.partition(ids, 100).stream().forEach(chunk -> two(chunk));
        var chunks = Lists.partition(ids, 100);
        for (var chunk : chunks) {
            three(chunk);
        }
    }

    private void one(List<String> some) {
        customers.findAllById(some);
    }

    private void two(List<String> some) {
        customers.findAllById(some);
    }

    private void three(List<String> some) {
        customers.findAllById(some);
    }

    static class Helper {
        private void load(Lookups.Customers customers, List<String> some) {
            customers.findAllById(some); // reported
        }
    }

    void whole(Helper helper, List<String> ids) {
        helper.load(customers, ids);
        helper.load(customers, List.of("a"));
    }

    interface Lists {
        static List<List<String>> partition(List<String> all, int size) {
            return List.of(all);
        }
    }
}
