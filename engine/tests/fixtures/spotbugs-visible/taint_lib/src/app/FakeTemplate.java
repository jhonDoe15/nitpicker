package app;
import java.util.List;
import java.util.Map;
public class FakeTemplate {
  public <T> List<T> queryForList(String sql, Map<String, ?> paramMap, Class<T> elementType) { return List.of(); }
  public List<String> call(String status) { return queryForList("select email from account where status = '" + status + "'", Map.of(), String.class); }
}
