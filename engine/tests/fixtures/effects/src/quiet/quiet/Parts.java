package quiet;

import com.google.common.collect.Lists;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.springframework.jdbc.core.namedparam.MapSqlParameterSource;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcOperations;
import org.springframework.jdbc.core.simple.JdbcClient;

/** A part of a list that reaches the query inside a map, a parameter object or a step of the query's own chain. */
public class Parts {
    private static final String BY_IDS = "select word from note where id in (:ids)";
    private final NamedParameterJdbcOperations jdbc;
    private final JdbcClient client;

    public Parts(NamedParameterJdbcOperations jdbc, JdbcClient client) {
        this.jdbc = jdbc;
        this.client = client;
    }

    public void sliceInMap(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            Map<String, ?> values = Map.of("ids", ids.subList(from, Math.min(from + 500, ids.size())));
            jdbc.queryForList(BY_IDS, values, String.class);
        }
    }

    public void partInMap(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            jdbc.queryForList(BY_IDS, Map.of("ids", part), String.class);
        }
    }

    public void partInFilledMap(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            Map<String, Object> values = new HashMap<>();
            values.put("ids", part.stream().map(id -> id + 1).toList());
            jdbc.queryForList(BY_IDS, values, String.class);
        }
    }

    public void partInSource(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            jdbc.update("delete from note where id in (:ids)", new MapSqlParameterSource("ids", part));
        }
    }

    public void partAddedToSource(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            MapSqlParameterSource values = new MapSqlParameterSource().addValue("kind", "old").addValue("ids", part);
            jdbc.update("delete from note where kind = :kind and id in (:ids)", values);
        }
    }

    public void partInEntries(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            jdbc.queryForList(BY_IDS, Map.ofEntries(Map.entry("ids", part)), String.class);
        }
    }

    public void partInStep(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            client.sql("delete from note where id in (:ids)").param("ids", part).update();
        }
    }

    public void sliceInEarlyStep(List<Long> ids) {
        for (int from = 0; from < ids.size(); from += 500) {
            client.sql("delete from note where kind = :kind and id in (:ids)")
                    .param("ids", ids.subList(from, Math.min(from + 500, ids.size()))).param("kind", "old").update();
        }
    }

    public void partInLambda(List<List<Long>> parts) {
        parts.forEach(part -> jdbc.queryForList(BY_IDS, Map.of("ids", part), String.class));
    }

    public void sliceToItsEnd(List<Long> ids) {
        int from = 0;
        while (from < ids.size()) {
            int to = Math.min(from + 500, ids.size());
            jdbc.queryForList(BY_IDS, Map.of("ids", ids.subList(from, to)), String.class);
            from = to;
        }
    }

    public void partCopiedByHand(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            List<Long> known = new ArrayList<>();
            for (Long id : part) {
                known.add(id + 1);
            }
            jdbc.queryForList(BY_IDS, Map.of("ids", known), String.class);
        }
    }

    public void sliceOfOneToItsEnd(List<Long> ids) {
        int from = 0;
        while (from < ids.size()) {
            int to = from + 1;
            jdbc.queryForList(BY_IDS, Map.of("ids", ids.subList(from, to)), String.class);
            from = to;
        }
    }

    public void overlappingSlices(List<Long> ids) {
        int from = 0;
        while (from < ids.size()) {
            int to = from + 1;
            jdbc.queryForList(BY_IDS, Map.of("ids", ids.subList(from, Math.min(from + 500, ids.size()))), String.class);
            from = to;
        }
    }

    public void allIdsPerOwner(List<Long> owners, List<Long> ids) {
        for (Long owner : owners) {
            List<Long> known = new ArrayList<>();
            for (Long id : ids) {
                known.add(id + owner);
            }
            jdbc.queryForList(BY_IDS, Map.of("ids", known), String.class);
        }
    }

    public void idInMap(List<Long> ids) {
        for (Long id : ids) {
            jdbc.queryForList(BY_IDS, Map.of("ids", id), String.class);
        }
    }

    public void idInListInMap(List<Long> ids) {
        for (Long id : ids) {
            jdbc.queryForList(BY_IDS, Map.of("ids", List.of(id)), String.class);
        }
    }

    public void idInStep(List<Long> ids) {
        for (Long id : ids) {
            client.sql("delete from note where id = :id").param("id", id).update();
        }
    }

    public void idInLambda(List<Long> ids) {
        ids.forEach(id -> jdbc.queryForList(BY_IDS, Map.of("ids", id), String.class));
    }

    public void singleSliceInMap(List<Long> ids) {
        for (int at = 0; at < ids.size(); at++) {
            jdbc.queryForList(BY_IDS, Map.of("ids", ids.subList(at, at + 1)), String.class);
        }
    }

    public void sizeInMap(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            jdbc.queryForList("select word from note limit :size", Map.of("size", part.size()), String.class);
        }
    }

    public void firstInMap(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            jdbc.queryForList(BY_IDS, Map.of("ids", part.get(0)), String.class);
        }
    }

    public void partNotUsed(List<Long> ids, Map<String, Object> values) {
        Map<String, Object> seen = new HashMap<>();
        for (List<Long> part : Lists.partition(ids, 500)) {
            seen.put("ids", part);
            jdbc.queryForList(BY_IDS, values, String.class);
        }
    }

    public void eachOwnerPart(List<Long> owners, List<Long> ids) {
        for (Long owner : owners) {
            for (List<Long> part : Lists.partition(ids, 500)) {
                jdbc.queryForList(BY_IDS, Map.of("ids", part, "owner", owner), String.class);
            }
        }
    }

    public void eachIdOfPart(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            for (Long id : part) {
                jdbc.queryForList(BY_IDS, Map.of("ids", id, "all", part), String.class);
            }
        }
    }
}
