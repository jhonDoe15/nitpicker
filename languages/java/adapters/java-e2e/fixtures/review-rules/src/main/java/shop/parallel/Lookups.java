package shop.parallel;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.net.URI;
import java.net.URL;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.sql.Connection;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.ForkJoinPool;
import java.util.stream.Collectors;
import org.springframework.data.repository.CrudRepository;
import org.springframework.jdbc.core.JdbcOperations;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.client.RestOperations;
import org.springframework.web.client.RestTemplate;

public class Lookups {
  private final HttpClient http;
  private final RestOperations rest;
  private final JdbcOperations jdbc;
  private final CrudRepository<String, Long> repository;
  private final Connection connection;
  private final ForkJoinPool pool = new ForkJoinPool(32);

  public Lookups(HttpClient http, RestOperations rest, JdbcOperations jdbc, CrudRepository<String, Long> repository,
      Connection connection) {
    this.http = http;
    this.rest = rest;
    this.jdbc = jdbc;
    this.repository = repository;
    this.connection = connection;
  }

  public List<String> bodies(List<URI> uris) {
    return uris.parallelStream()
        .map(uri -> send(HttpRequest.newBuilder(uri).build())) // violation: HttpWithoutTimeout
        .collect(Collectors.toList());
  }

  public List<String> fetched(List<URI> uris) {
    return uris.parallelStream()
        .map(uri -> {
          try {
            return http.send(HttpRequest.newBuilder(uri).build(), HttpResponse.BodyHandlers.ofString()).body(); // violation: IoCallInLoop, ParallelStreamBlockingIo, HttpWithoutTimeout
          } catch (IOException | InterruptedException e) {
            throw new IllegalStateException(e);
          }
        })
        .collect(Collectors.toList());
  }

  public List<String> quoted(List<String> ids) {
    return ids.stream().parallel().map(id -> rest.getForObject("/quotes/" + id, String.class)).toList(); // violation: IoCallInLoop, ParallelStreamBlockingIo
  }

  public void counted(List<String> names) {
    names.parallelStream().forEach(n -> jdbc.update("update totals set seen = seen + 1 where name = ?", n)); // violation: IoCallInLoop, ParallelStreamBlockingIo
  }

  public long known(List<String> names) {
    return names.parallelStream().filter(n -> repository.count() > 0).count(); // violation: IoCallInLoop, ParallelStreamBlockingIo
  }

  public void marked(List<String> ids) {
    ids.parallelStream().forEach(id -> {
      try (Statement statement = connection.createStatement()) { // violation: IoCallInLoop
        statement.executeUpdate("update marks set done = 1 where id = " + id); // violation: IoCallInLoop, ParallelStreamBlockingIo
      } catch (SQLException e) {
        throw new IllegalStateException(e);
      }
    });
  }

  public List<Integer> sizes(List<URL> urls) {
    return urls.parallelStream().map(url -> {
      try (InputStream in = url.openStream()) {
        return in.readAllBytes().length;
      } catch (IOException e) {
        throw new UncheckedIOException(e);
      }
    }).toList();
  }

  @Transactional
  public void inTransaction(List<String> names) {
    names.parallelStream().forEach(n -> repository.count()); // violation: IoCallInLoop, ParallelStreamInTransaction
  }

  public List<String> sequential(List<String> ids) {
    return ids.stream().map(id -> rest.getForObject("/quotes/" + id, String.class)).toList(); // violation: IoCallInLoop
  }

  public List<String> madeSequential(List<String> ids) {
    return ids.parallelStream().sequential().map(id -> rest.getForObject("/quotes/" + id, String.class)).toList(); // violation: IoCallInLoop
  }

  public List<String> afterCollect(List<String> ids) {
    return ids.parallelStream().map(String::trim).collect(Collectors.toList()).stream()
        .map(id -> rest.getForObject("/quotes/" + id, String.class)).toList(); // violation: IoCallInLoop
  }

  public List<String> onOwnPool(List<String> ids) throws Exception {
    return pool.submit(() -> ids.parallelStream().map(id -> rest.getForObject("/quotes/" + id, String.class)).toList()).get(); // violation: UnboundedWait, IoCallInLoop
  }

  public List<Integer> computed(List<String> ids) {
    return ids.parallelStream().map(String::length).toList();
  }

  public HttpClient built(List<String> ids) {
    ids.parallelStream().forEach(id -> HttpClient.newHttpClient()); // violation: IoCallInLoop, HttpWithoutTimeout
    return http;
  }


  public List<CompletableFuture<String>> handedOff(List<String> ids, ExecutorService io) {
    return ids.parallelStream()
        .map(id -> CompletableFuture.supplyAsync(() -> rest.getForObject("/quotes/" + id, String.class), io)) // violation: IoCallInLoop
        .toList();
  }

  public void submitted(List<String> ids, ExecutorService io) {
    ids.parallelStream().forEach(id -> io.submit(() -> jdbc.update("update marks set done = 1 where id = ?", id))); // violation: IoCallInLoop
    ids.parallelStream().forEach(id -> io.execute(new Runnable() {
      @Override
      public void run() {
        jdbc.update("update marks set done = 1 where id = ?", id); // violation: IoCallInLoop
      }
    }));
  }

  public int converters(List<String> ids, RestTemplate template) {
    return ids.parallelStream().mapToInt(id -> template.getMessageConverters().size()).sum();
  }

  public CompletableFuture<List<String>> onOwnPoolAsync(List<String> ids) {
    return CompletableFuture.supplyAsync(
        () -> ids.parallelStream().map(id -> rest.getForObject("/quotes/" + id, String.class)).toList(), pool); // violation: IoCallInLoop
  }

  public List<Integer> resources(List<String> names, ClassLoader loader) {
    return names.parallelStream().map(name -> {
      try (InputStream in = loader.getResource(name).openStream()) {
        return in.readAllBytes().length;
      } catch (IOException e) {
        throw new UncheckedIOException(e);
      }
    }).toList();
  }

  public List<String> fanned(Fan fan) {
    return fan.parallel().map(id -> rest.getForObject("/quotes/" + id, String.class)); // violation: IoCallInLoop
  }

  public interface Fan {
    Fan parallel();

    List<String> map(java.util.function.Function<String, String> mapper);
  }

  private String send(HttpRequest request) {
    return request.uri().toString();
  }
}
