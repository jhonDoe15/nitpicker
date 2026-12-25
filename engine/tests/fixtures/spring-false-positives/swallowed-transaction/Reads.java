import jakarta.persistence.EntityManager;
import jakarta.persistence.NoResultException;
import java.util.Optional;
import org.springframework.dao.DataAccessException;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.dao.IncorrectResultSizeDataAccessException;
import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.jdbc.core.RowMapper;
import org.springframework.jdbc.core.namedparam.NamedParameterJdbcTemplate;
import org.springframework.transaction.annotation.Transactional;

@Transactional
class Reads {
  private JdbcTemplate jdbc;
  private NamedParameterJdbcTemplate named;
  private EntityManager entities;
  private Lookups lookups;
  private RowMapper<String> mapper;

  String oneRow(String key) {
    try {
      return this.jdbc.queryForObject("select", String.class, key);
    } catch (EmptyResultDataAccessException e) {
      return null;
    }
  }

  Object manyRows(String key) {
    try {
      return named.queryForList("select", key);
    } catch (IncorrectResultSizeDataAccessException e) {
      return null;
    }
  }

  Object found(String key) {
    try {
      return Optional.ofNullable(entities.createQuery("from " + Order.class.getSimpleName()).getSingleResult());
    } catch (NoResultException e) {
      return Optional.empty();
    }
  }

  void write(String key) {
    try {
      jdbc.update("delete", key);
    } catch (EmptyResultDataAccessException e) { // reported: not a read
      clear();
    }
  }

  void throughProjectCode(String key) {
    try {
      lookups.queryForObject(key);
    } catch (EmptyResultDataAccessException e) { // reported: not a JDBC template
      clear();
    }
  }

  void rowsMappedElsewhere(String key) {
    try {
      jdbc.queryForObject("select", mapper, key);
    } catch (EmptyResultDataAccessException e) { // reported: the mapper is not shown
      clear();
    }
  }

  void broaderCatch(String key) {
    try {
      jdbc.queryForObject("select", String.class, key);
    } catch (DataAccessException e) { // reported: more than a missing row
      clear();
    }
  }

  private void clear() {}
}
