package app;
import java.util.List;
import java.util.Map;
public class UnkTemplate extends other.Mystery {
  public List<String> call(String status) { return queryForList("select email from account where status = '" + status + "'", Map.of(), String.class); }
}
