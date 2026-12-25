package quiet;

import com.google.common.collect.Lists;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.springframework.data.repository.Repository;

/** An element that is Iterable or a map is one row, not a part, and a page of unknown or single width is no part. */
public class PartShapes {
    public interface Tree extends Iterable<Tree> {
        Long id();
    }

    public interface RowRepository extends Repository<Note, Long> {
        List<Long> findByPath(Path path);

        List<Long> findByRow(Map<String, Object> row);

        List<Long> findByTree(Tree tree);

        List<Long> findByIdIn(List<Long> ids);

        void deleteByIdIn(List<Long> ids);
    }

    private final RowRepository repository;

    public PartShapes(RowRepository repository) {
        this.repository = repository;
    }

    public void rowsOfEachPath(List<Path> files) {
        for (Path file : files) {
            repository.deleteByIdIn(repository.findByPath(file));
        }
    }

    public void rowsOfEachTree(Tree root) {
        for (Tree node : root) {
            List<Long> found = repository.findByTree(node);
            repository.deleteByIdIn(found);
        }
    }

    public void rowsOfEachMap(List<Map<String, Object>> rows) {
        for (Map<String, Object> row : rows) {
            List<Long> found = repository.findByRow(row);
            repository.deleteByIdIn(found);
        }
    }

    public void listFilledFromEachMap(List<Map<String, Object>> rows) {
        for (Map<String, Object> row : rows) {
            List<Long> found = new ArrayList<>();
            row.forEach((key, value) -> found.add((Long) value));
            repository.deleteByIdIn(found);
        }
    }

    public void pagesOfUnknownWidth(List<Long> ids, int width) {
        for (int page = 0; page < ids.size(); page++) {
            repository.findByIdIn(ids.subList(page * width, (page + 1) * width));
        }
    }

    public void rowsOfPartInALambda(List<Long> ids) {
        Lists.partition(ids, 500).forEach(part -> {
            List<Long> found = repository.findByIdIn(part);
            repository.deleteByIdIn(found);
        });
    }
}
