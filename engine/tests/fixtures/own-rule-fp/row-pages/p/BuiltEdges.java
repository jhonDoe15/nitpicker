package p;

import jakarta.persistence.EntityManager;
import java.util.List;
import org.apache.ibatis.annotations.Select;
import org.springframework.data.mongodb.core.query.Query;

public class BuiltEdges {
    private final EntityManager entities;

    BuiltEdges(EntityManager entities) {
        this.entities = entities;
    }

    Query byFactory(Object criteria, int page) {
        return Query.query(criteria).skip(page); // reported
    }

    Query assignedLater(int page) {
        Query query;
        query = new Query();
        query.skip(page); // reported
        return query;
    }

    List<String> streamSkip(Loader mongo) {
        return mongo.find(new Query()).stream().skip(1).toList();
    }

    List<String> sortedByVariable(int page, boolean sorted) {
        String order = "";
        if (sorted) {
            order = " order by c.name";
        }
        StringBuilder text = new StringBuilder("select c from Customer c");
        text.append(order);
        return entities.createQuery(text.toString(), String.class).setFirstResult(page).getResultList();
    }

    Object counted() {
        StringBuilder text = new StringBuilder(256);
        text.append("select count(c) from Customer c");
        return entities.createQuery(text.toString(), Long.class).setMaxResults(1).getSingleResult();
    }

    List<String> chained(int page) {
        return entities.createQuery(new StringBuilder("select c from Customer c").append(" where 1 = 1").toString(), String.class)
                .setFirstResult(page) // reported
                .getResultList();
    }

    String limited() {
        StringBuilder text = new StringBuilder("select id from customer");
        text.append(" limit ? offset ?");
        return text.toString(); // reported
    }

    String schemaName() {
        return "select id from ${schema}.customer limit ? offset ?"; // reported
    }

    interface Rows {
        @Select({"select id from customer", "limit #{size} offset #{start}"})
        List<String> inTwoStrings(int size, int start); // reported on the line above

        @Select({"select id from customer", "order by id limit #{size} offset #{start}"})
        List<String> sortedInTwoStrings(int size, int start);
    }

    interface Loader {
        List<String> find(Query query);
    }
}
