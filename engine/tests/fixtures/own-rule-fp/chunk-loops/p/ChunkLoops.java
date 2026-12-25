package p;

import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

interface OrderRepository {
    List<String> findByCustomerIdIn(List<String> ids);

    List<String> findByCustomerId(String id);

    int deleteByIdIn(List<String> ids);
}

interface NamedJdbcTemplate {
    List<String> queryForList(String sql, Map<String, ?> values);

    Query sql(String text);

    int update(String sql, Object value);
}

interface Query {
    Query param(String name, Object value);

    List<String> list();
}

final class Chunks {
    static <T> List<List<T>> partition(List<T> all, int size) {
        List<List<T>> parts = new ArrayList<>();
        for (int start = 0; start < all.size(); start += size) {
            parts.add(all.subList(start, Math.min(start + size, all.size())));
        }
        return parts;
    }
}

class ChunkLoops {
    private OrderRepository orderRepository;
    private NamedJdbcTemplate jdbcTemplate;

    void rowsOfOneBatch(Connection connection, List<String> names) throws SQLException {
        try (PreparedStatement statement = connection.prepareStatement("insert into t(name) values (?)")) {
            for (String name : names) {
                statement.setString(1, name);
                statement.addBatch();
            }
            statement.executeBatch();
        }
    }

    void statementsOfOneBatch(Statement statement, List<String> tables) throws SQLException {
        for (String table : tables) {
            statement.addBatch("analyze " + table);
        }
        statement.executeBatch();
    }

    void batchSentEveryHundredRows(PreparedStatement statement, List<String> names) throws SQLException {
        int waiting = 0;
        for (String name : names) {
            statement.setString(1, name);
            statement.addBatch();
            if (++waiting % 100 == 0) {
                statement.executeBatch();
            }
        }
        statement.executeBatch();
    }

    List<String> sliceToARepository(List<String> ids) {
        List<String> found = new ArrayList<>();
        for (int start = 0; start < ids.size(); start += 500) {
            found.addAll(orderRepository.findByCustomerIdIn(ids.subList(start, Math.min(start + 500, ids.size()))));
        }
        return found;
    }

    void sliceInAVariable(List<String> ids) {
        for (int start = 0; start < ids.size(); start += 500) {
            List<String> part = ids.subList(start, Math.min(start + 500, ids.size()));
            orderRepository.deleteByIdIn(part);
        }
    }

    List<String> sliceInAMap(List<String> ids) {
        List<String> found = new ArrayList<>();
        for (int start = 0; start < ids.size(); start += 500) {
            Map<String, ?> values = Map.of("ids", ids.subList(start, Math.min(start + 500, ids.size())));
            found.addAll(jdbcTemplate.queryForList("select n from t where id in (:ids)", values));
        }
        return found;
    }

    List<String> sliceInAnEarlyStep(List<String> ids) {
        List<String> found = new ArrayList<>();
        for (int start = 0; start < ids.size(); start += 500) {
            found.addAll(jdbcTemplate.sql("select n from t where id in (:ids)")
                .param("ids", ids.subList(start, Math.min(start + 500, ids.size()))).list());
        }
        return found;
    }

    List<String> partsInAMap(List<String> ids) {
        List<String> found = new ArrayList<>();
        for (List<String> part : Chunks.partition(ids, 500)) {
            found.addAll(jdbcTemplate.queryForList("select n from t where id in (:ids)", Map.of("ids", part)));
        }
        return found;
    }

    void oneStatementPerRow(PreparedStatement statement, List<String> names) throws SQLException {
        for (String name : names) {
            statement.setString(1, name);
            statement.executeUpdate();
        }
    }

    void batchOfOneRowSentEachTime(PreparedStatement statement, List<String> names) throws SQLException {
        for (String name : names) {
            statement.setString(1, name);
            statement.addBatch();
            statement.executeBatch();
        }
    }

    void sliceOfOneItem(List<String> ids) {
        for (int at = 0; at < ids.size(); at++) {
            orderRepository.findByCustomerIdIn(ids.subList(at, at + 1));
        }
    }

    void sliceNotUsedByTheQuery(List<String> ids, String owner) {
        for (int start = 0; start < ids.size(); start += 500) {
            List<String> part = ids.subList(start, Math.min(start + 500, ids.size()));
            part.forEach(System.out::println);
            orderRepository.findByCustomerId(owner);
        }
    }

    void eachItemOfAPart(List<String> ids) {
        for (List<String> part : Chunks.partition(ids, 500)) {
            for (String id : part) {
                orderRepository.findByCustomerId(id);
            }
        }
    }

    void eachItemAlone(List<String> ids) {
        for (String id : ids) {
            jdbcTemplate.update("delete from t where id = ?", id);
        }
    }
}
