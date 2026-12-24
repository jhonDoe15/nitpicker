package p;

import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;

interface RowRepository {
    List<String> findByIdIn(List<String> ids);

    List<String> findByOwner(String owner);

    List<String> findByOwnerIn(String owner, List<String> ids);

    List<String> findPage(int size);

    List<String> search(Object filter);
}

interface RowJdbcTemplate {
    List<String> queryForList(String sql, Object values);
}

final class Values {
    Values addValue(String name, Object value) {
        return this;
    }
}

final class Filter {
    Filter(List<String> ids) {
    }

    static FilterBuilder builder() {
        return new FilterBuilder();
    }
}

final class FilterBuilder {
    FilterBuilder ids(List<String> ids) {
        return this;
    }

    FilterBuilder limit(int limit) {
        return this;
    }

    Filter build() {
        return null;
    }
}

class QuietChunks {
    private static final int SIZE = 500;
    private RowRepository rowRepository;
    private RowJdbcTemplate jdbcTemplate;

    void steppedByAnAddition(List<String> ids, int size) {
        for (int start = 0; start < ids.size(); start = start + size) {
            rowRepository.findByIdIn(ids.subList(start, Math.min(start + size, ids.size())));
        }
    }

    void steppedInAWhile(List<String> ids) {
        int start = 0;
        while (start < ids.size()) {
            List<String> part = ids.subList(start, Math.min(start + SIZE, ids.size()));
            rowRepository.findByIdIn(part);
            start += SIZE;
        }
    }

    void copiedSlice(List<String> ids) {
        for (int start = 0; start < ids.size(); start += SIZE) {
            List<String> part = new ArrayList<>(ids.subList(start, Math.min(start + SIZE, ids.size())));
            rowRepository.findByIdIn(part);
        }
    }

    void assignedSlice(List<String> ids) {
        List<String> part;
        for (int start = 0; start < ids.size(); start += SIZE) {
            part = ids.subList(start, Math.min(start + SIZE, ids.size()));
            rowRepository.findByIdIn(part);
        }
    }

    void filledMap(List<List<String>> parts) {
        for (List<String> part : parts) {
            Map<String, Object> values = new HashMap<>();
            values.put("ids", part);
            jdbcTemplate.queryForList("select n from t where id in (:ids)", values);
        }
    }

    void parameterObject(List<List<String>> parts) {
        for (List<String> part : parts) {
            jdbcTemplate.queryForList("select n from t where id in (:ids)", new Values().addValue("ids", part));
            rowRepository.search(new Filter(part));
            rowRepository.search(Filter.builder().ids(part).limit(5).build());
        }
    }

    void streamedPart(List<List<String>> parts) {
        for (List<String> part : parts) {
            rowRepository.findByIdIn(part.stream().map(id -> id.trim()).collect(Collectors.toList()));
            List<String> names = part.stream().map(String::trim).toList();
            Map<String, Object> values = Map.of("names", names);
            jdbcTemplate.queryForList("select n from t where name in (:names)", values);
        }
    }

    void partsInALambda(List<List<String>> parts) {
        parts.forEach(part -> jdbcTemplate.queryForList("select n from t where id in (:ids)", Map.of("ids", part)));
    }

    void batchPerPart(PreparedStatement statement, List<List<String>> parts) throws SQLException {
        for (List<String> part : parts) {
            for (String id : part) {
                statement.setString(1, id);
                statement.addBatch();
            }
            statement.executeBatch();
        }
    }

    void clearedBatch(PreparedStatement statement, List<String> ids) throws SQLException {
        int waiting = 0;
        for (String id : ids) {
            statement.clearParameters();
            statement.setString(1, id);
            statement.addBatch();
            if (++waiting % SIZE == 0) {
                statement.executeBatch();
                statement.clearBatch();
            }
        }
    }

    void committedPerBatch(Connection connection, PreparedStatement statement, List<String> ids) throws SQLException {
        int waiting = 0;
        for (String id : ids) {
            if (id != null) {
                statement.setString(1, id);
                statement.addBatch();
                if (++waiting % SIZE == 0) {
                    int[] counts = statement.executeBatch();
                    connection.commit();
                }
            }
        }
    }

    void committedAfterAGuard(Connection connection, PreparedStatement statement, List<String> ids)
            throws SQLException {
        int waiting = 0;
        for (String id : ids) {
            if (id.isEmpty()) {
                continue;
            }
            statement.setString(1, id);
            statement.addBatch();
            if (++waiting % SIZE != 0) {
                continue;
            }
            statement.executeBatch();
            connection.commit();
        }
    }

    void batchAfterAGuard(PreparedStatement statement, List<String> ids) throws SQLException {
        int waiting = 0;
        for (String id : ids) {
            statement.setString(1, id);
            statement.addBatch();
            if (++waiting % SIZE != 0) {
                continue;
            }
            statement.executeLargeBatch();
        }
    }
}

class LoudChunks {
    private static final int SIZE = 500;
    private RowRepository rowRepository;
    private RowJdbcTemplate jdbcTemplate;

    void sizeOfThePart(List<List<String>> parts) {
        for (List<String> part : parts) {
            rowRepository.findPage(part.size()); // loud
            rowRepository.findByOwner(part.get(0)); // loud
        }
    }

    void singleItemInAMap(List<String> ids) {
        for (String id : ids) {
            jdbcTemplate.queryForList("select n from t where id = :id", Map.of("id", id)); // loud
        }
        for (int at = 0; at < ids.size(); at += 1) {
            jdbcTemplate.queryForList("select n from t where id in (:ids)", Map.of("ids", ids.subList(at, at + 1))); // loud
        }
    }

    void filledBeforeTheLoop(List<List<String>> parts, Map<String, Object> values, String owner) {
        List<String> seen = new ArrayList<>();
        for (List<String> part : parts) {
            seen.addAll(part);
            rowRepository.findByOwner(owner); // loud
        }
    }

    void slicesOfEachOwner(List<String> owners, List<String> ids) {
        for (String owner : owners) {
            for (int start = 0; start < ids.size(); start += SIZE) {
                rowRepository.findByOwnerIn(owner, ids.subList(start, Math.min(start + SIZE, ids.size()))); // loud
            }
        }
    }

    void itemsOfASlice(List<String> ids) {
        for (int start = 0; start < ids.size(); start += SIZE) {
            List<String> part = ids.subList(start, Math.min(start + SIZE, ids.size()));
            for (String id : part) {
                rowRepository.findByOwner(id); // loud
                rowRepository.findByOwnerIn(id, new ArrayList<>(ids.subList(0, 3))); // loud
            }
            part.forEach(id -> rowRepository.findByOwner(id)); // loud
        }
    }

    void fixedSlicePerItem(List<String> owners, List<String> ids) {
        for (int at = 0; at < owners.size(); at += 2) {
            rowRepository.findByOwnerIn(owners.get(at), ids.subList(0, 3)); // loud
        }
    }

    void batchPerOrder(PreparedStatement statement, List<List<String>> orders, List<String> lines) throws SQLException {
        for (List<String> order : orders) {
            for (String line : lines) {
                statement.setString(1, line);
                statement.addBatch();
            }
            statement.executeBatch(); // loud
        }
    }

    void batchInsideAnInnerLoop(PreparedStatement statement, List<String> ids, boolean busy) throws SQLException {
        for (int round = 0; round < 3; round++) {
            if (busy) {
                for (String id : ids) {
                    statement.setString(1, id);
                    statement.addBatch();
                    statement.executeBatch(); // loud
                }
            }
        }
    }
    void batchOfOneBehindACondition(PreparedStatement statement, List<String> ids) throws SQLException {
        for (String id : ids) {
            if (id != null) {
                statement.setString(1, id);
                statement.addBatch();
                statement.executeBatch(); // loud
            }
        }
    }

    void batchOfOneAfterAGuard(PreparedStatement statement, List<String> ids) throws SQLException {
        for (String id : ids) {
            if (id.isEmpty()) {
                continue;
            }
            statement.setString(1, id);
            statement.addBatch();
            statement.executeBatch(); // loud
        }
    }

    void committedPerRow(Connection connection, PreparedStatement statement, List<String> ids) throws SQLException {
        int waiting = 0;
        for (String id : ids) {
            statement.setString(1, id);
            statement.addBatch();
            if (++waiting % SIZE == 0) {
                statement.executeBatch();
            }
            connection.commit(); // loud
        }
        for (String id : ids) {
            statement.setString(1, id);
            statement.addBatch();
            statement.executeBatch(); // loud
            connection.commit(); // loud
        }
    }
}
