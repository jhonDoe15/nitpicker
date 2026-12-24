package p;

import jakarta.persistence.criteria.Expression;
import jakarta.validation.constraints.Size;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Pageable;
import org.springframework.data.repository.Repository;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcTemplate;

public class Lookups {
    interface Customers extends Repository<String, String> {
        List<String> findAllById(List<String> ids);

        Page<String> findAll(Pageable paging);

        List<String> findByState(String state);
    }

    record Limited(@Size(max = 100) List<String> ids) {}

    record AtLeastOne(@Size(min = 1) List<String> ids) {}

    private static final String BY_IDS = "select name from customer where id in (:ids)";

    private final Customers customers;
    private final JdbcTemplate jdbc;
    private final NamedParameterJdbcTemplate named;

    Lookups(Customers customers, JdbcTemplate jdbc, NamedParameterJdbcTemplate named) {
        this.customers = customers;
        this.jdbc = jdbc;
        this.named = named;
    }

    List<String> limitedField(Limited body) {
        return customers.findAllById(body.ids());
    }

    List<String> limitedParameter(@Size(max = 100) List<String> ids) {
        return customers.findAllById(ids);
    }

    List<String> onePage(int page) {
        List<String> ids = customers.findAll(PageRequest.of(page, 100)).getContent().stream().distinct().toList();
        return customers.findAllById(ids);
    }

    List<String> inParts(List<String> ids) {
        List<String> names = new ArrayList<>();
        for (int start = 0; start < ids.size(); start += 500) {
            names.addAll(part(ids.subList(start, Math.min(start + 500, ids.size()))));
        }
        return names;
    }

    private List<String> part(List<String> some) {
        return customers.findAllById(some);
    }

    List<String> oneArray(List<String> ids) {
        return jdbc.queryForList("select name from customer where id = any(?)", String.class, (Object) ids.toArray());
    }

    Object fixedCriteria(Expression<String> state) {
        return state.in(List.of("new", "open"));
    }

    List<String> fixedNamed() {
        return named.queryForList(BY_IDS, Map.of("ids", List.of("1", "2")), String.class);
    }

    List<String> atLeastOne(AtLeastOne body) {
        return customers.findAllById(body.ids());
    }

    List<String> allRows() {
        List<String> ids = customers.findByState("open").stream().distinct().toList();
        return customers.findAllById(ids);
    }

    Object criteria(Expression<String> id, List<String> ids) {
        return id.in(ids);
    }

    List<String> namedParameter(List<String> ids) {
        return named.queryForList(BY_IDS, Map.of("ids", ids), String.class);
    }

    List<String> placeholders(List<String> ids) {
        String marks = String.join(",", Collections.nCopies(ids.size(), "?"));
        return jdbc.queryForList("select name from customer where id in (" + marks + ")", String.class, ids.toArray());
    }
}
