package p;

import jakarta.persistence.EntityManager;
import jakarta.persistence.TypedQuery;
import java.util.List;
import org.apache.ibatis.annotations.Select;
import org.springframework.data.domain.Sort;
import org.springframework.data.mongodb.core.query.Query;

public class BuiltPages {
    interface Customers {
        @Select("select id from customer limit #{size} offset #{start}")
        List<String> page(int size, int start);

        @Select("select id from customer order by id limit #{size} offset #{start}")
        List<String> sortedPage(int size, int start);
    }

    private final EntityManager entities;

    BuiltPages(EntityManager entities) {
        this.entities = entities;
    }

    Query documents(int page) {
        return new Query().skip(page * 20L).limit(20);
    }

    Query sortedDocuments(int page) {
        return new Query().with(Sort.by("id")).skip(page * 20L).limit(20);
    }

    Query sortedLater(int page) {
        Query query = new Query().skip(page * 20L).limit(20);
        query.with(Sort.by("id"));
        return query;
    }

    List<String> built(int page, String name) {
        StringBuilder text = new StringBuilder("select c.id from Customer c");
        if (name != null) {
            text.append(" where c.name = :name");
        }
        TypedQuery<String> query = entities.createQuery(text.toString(), String.class);
        query.setFirstResult(page * 20);
        return query.getResultList();
    }

    List<String> builtSorted(int page, String name) {
        StringBuilder text = new StringBuilder("select c.id from Customer c");
        if (name != null) {
            text.append(" where c.name = :name");
        }
        text.append(" order by c.id");
        TypedQuery<String> query = entities.createQuery(text.toString(), String.class);
        query.setFirstResult(page * 20);
        return query.getResultList();
    }

    List<String> builtByOthers(int page, String order) {
        StringBuilder text = new StringBuilder("select c.id from Customer c");
        text.append(order);
        TypedQuery<String> query = entities.createQuery(text.toString(), String.class);
        query.setFirstResult(page * 20);
        return query.getResultList();
    }

    interface Splits {
        @Select({"select id from customer", "limit #{size}"})
        List<String> page(int size);

        @Select({"select id from customer", "order by id limit #{size}"})
        List<String> sortedPage(int size);
    }
}
