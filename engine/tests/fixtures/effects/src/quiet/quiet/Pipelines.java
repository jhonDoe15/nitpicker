package quiet;

import java.util.List;
import java.util.stream.Stream;
import org.springframework.web.client.RestOperations;

/** Remote calls per element of a stream: the last `parallel` or `sequential` decides for the whole pipeline. */
public class Pipelines {
    private final RestOperations rest;

    public Pipelines(RestOperations rest) {
        this.rest = rest;
    }

    private String load(String id) {
        return rest.getForObject("/quotes/" + id, String.class);
    }

    public List<String> parallelEach(List<String> ids) {
        return ids.parallelStream().map(this::load).toList();
    }

    public List<String> parallelAgainEach(List<String> ids) {
        return ids.parallelStream().sequential().filter(id -> !id.isEmpty()).parallel().map(this::load).toList();
    }

    public List<String> parallelLaterEach(List<String> ids) {
        return ids.stream().map(this::load).sorted().parallel().toList();
    }

    public List<String> parallelInLocalEach(List<String> ids) {
        Stream<String> quotes = ids.stream().map(this::load);
        Stream<String> faster = quotes.parallel();
        return faster.toList();
    }

    public List<String> sequentialEach(List<String> ids) {
        return ids.parallelStream().sequential().map(this::load).toList();
    }

    public List<String> sequentialLaterEach(List<String> ids) {
        return ids.parallelStream().map(this::load).filter(quote -> !quote.isEmpty()).sequential().toList();
    }

    public List<String> maybeParallelEach(List<String> ids, boolean many) {
        Stream<String> quotes = ids.stream().map(this::load);
        if (many) {
            quotes = quotes.parallel();
        }
        return quotes.toList();
    }

    public Stream<String> maybeParallelReturned(List<String> ids, boolean many) {
        Stream<String> quotes = ids.stream().map(this::load);
        return many ? quotes.parallel() : quotes;
    }

    public List<String> otherParallelEach(List<String> ids) {
        List<String> quotes = ids.stream().map(this::load).toList();
        return quotes.parallelStream().map(String::trim).toList();
    }

    public int pulledEach(List<String> ids) {
        java.util.Iterator<String> loaded = ids.stream().map(this::load).parallel().iterator();
        return loaded.next().length();
    }
}
