package p;

import com.google.common.collect.Lists;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

interface ShapeRepository {
    List<String> findByIdIn(List<String> ids);

    void deleteByIdIn(List<String> ids);

    void deleteAllOf(String[] ids);

    List<String> findByOwner(String owner);

    List<String> findByPath(Path path);

    void deleteOne(String id);

    void mark(String id, List<String> all);
}

interface Tree extends Iterable<Tree> {
    String name();
}

class LoudShapes {
    private static final int ONE = 1;
    private ShapeRepository repository;

    static List<String[]> batch(List<String> ids) {
        return null;
    }

    static List<String[]> batch(List<String> ids, int size) {
        return null;
    }

    static List<List<String>> partition(List<String> ids, int size) {
        return null;
    }

    static List<String[]> rowsOf(List<List<String>> parts) {
        return null;
    }

    void loopInsideTheBuffer(List<String> ids) {
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            if (buffer.size() >= 500) {
                for (int at = 0; at < buffer.size(); at++) {
                    repository.findByOwner(buffer.get(at)); // loud
                }
                for (String one : buffer) {
                    repository.mark(one, buffer); // loud
                }
                buffer.forEach(one -> repository.mark(one, buffer)); // loud
                buffer.clear();
            }
        }
    }

    void bufferOfAConstantOne(List<String> ids) {
        final int most = 1;
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            if (buffer.size() >= ONE) {
                repository.deleteByIdIn(buffer); // loud
                buffer.clear();
            }
            buffer.add(id);
            if (buffer.size() >= most) {
                repository.deleteByIdIn(buffer); // loud
                buffer.clear();
            }
        }
    }

    void bufferOfUnprovenSize(List<String> ids, int size) {
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            if (buffer.size() >= size) {
                repository.deleteByIdIn(buffer); // loud
                buffer.clear();
            }
            buffer.add(id);
            if (buffer.size() >= 500 || id != null) {
                repository.deleteByIdIn(buffer); // loud
                buffer.clear();
            }
        }
    }

    void pagesOfOne(List<String> ids, int width) {
        final int one = 1;
        for (int page = 0; page < ids.size(); page++) {
            repository.findByIdIn(ids.subList(page * ONE, (page + 1) * ONE)); // loud
            repository.findByIdIn(ids.subList(page * one, (page + 1) * one)); // loud
            repository.findByIdIn(ids.subList(page * width, (page + 1) * width)); // loud
        }
    }

    void helpersThatAreNotKnown(List<String> ids) {
        for (String[] row : batch(ids)) {
            repository.deleteAllOf(row); // loud
        }
        for (String[] row : batch(ids, 100)) {
            repository.deleteAllOf(row); // loud
        }
        for (String[] row : rowsOf(partition(ids, 500))) {
            repository.deleteAllOf(row); // loud
        }
        partition(ids, 500).forEach(repository::deleteByIdIn); // loud
        partition(ids, 500).stream().flatMap(List::stream).map(id -> new String[] {id})
            .forEach(row -> repository.deleteAllOf(row)); // loud
    }

    void partsOfOne(List<String> ids) {
        Lists.partition(ids, 1).forEach(repository::deleteByIdIn); // loud
        Lists.partition(ids, ONE).forEach(repository::deleteByIdIn); // loud
    }

    void rowsThatAreNoPart(List<Path> files, Tree root) {
        for (Path file : files) {
            List<String> found = repository.findByPath(file); // loud
            repository.deleteByIdIn(found); // loud
        }
        for (Tree node : root) {
            List<String> names = new ArrayList<>();
            for (Tree one : node) {
                names.add(one.name());
            }
            repository.deleteByIdIn(names); // loud
        }
    }

    void partNamedElsewhere(List<String> ids) {
        List<List<String>> parts = Lists.partition(ids, 500);
        parts.forEach(repository::deleteByIdIn);
    }

    void plainListOfTheSameName(List<String> ids) {
        List<String> parts = ids;
        parts.forEach(repository::deleteOne); // loud
    }
}
