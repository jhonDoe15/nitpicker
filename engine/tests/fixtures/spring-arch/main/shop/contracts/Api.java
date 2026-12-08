package shop.contracts;

import jakarta.persistence.EntityManager;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.http.HttpServletRequest;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.List;
import java.util.function.Supplier;
import org.springframework.context.annotation.Bean;
import org.springframework.http.RequestEntity;
import shop.layers.data.ItemRepository;

public class Api implements Supplier<Connection> {
  public Connection open() {
    return null;
  }

  public void take(List<? extends ResultSet> rows) {}

  public <T extends Statement> T run(T statement) {
    return statement;
  }

  public PreparedStatement prepared() {
    return null;
  }

  public ResultSet[] many() {
    return null;
  }

  public void respond(ServletResponse response) {}

  public void handle(HttpServletRequest request, ServletResponse response, Connection connection) {}

  public void late(ServletResponse response, HttpServletRequest request) {}

  public RequestEntity<String> outbound() {
    return null;
  }

  public ItemRepository items() {
    return null;
  }

  @Override
  public Connection get() {
    return null;
  }

  @Override
  public String toString() {
    return "";
  }

  public boolean equals(Connection other) {
    return false;
  }

  @Bean
  public javax.sql.DataSource source() {
    return null;
  }

  @Wired
  public EntityManager wired() {
    return null;
  }

  public void a$b(Connection connection) {}

  public static Api create(Connection connection) {
    return new Api();
  }

  public static Holder make(EntityManager manager) {
    return null;
  }

  public static Empty empty(EntityManager manager) {
    return null;
  }

  public static Connection direct(EntityManager manager) {
    return null;
  }

  Connection hidden() {
    return null;
  }

  protected Connection guarded() {
    return null;
  }

  public static class Batch {
    public void run(Connection connection) {}
  }

  protected static class Guarded {
    public void run(Connection connection) {}
  }

  static class Quiet {
    public void run(Connection connection) {}
  }

  public class Inner {
    public ResultSet rows() {
      return null;
    }

    public Runnable task() {
      return new Runnable() {
        public void run() {}

        public Connection leak() {
          return null;
        }
      };
    }
  }
}
