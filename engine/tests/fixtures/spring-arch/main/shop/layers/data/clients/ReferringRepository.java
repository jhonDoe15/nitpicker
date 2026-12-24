package shop.layers.data.clients;

import java.util.function.Function;
import java.util.function.Supplier;
import org.springframework.stereotype.Repository;

@Repository
public class ReferringRepository {
  Function<Object, String> instance() {
    return keep(LookupService::name);
  }

  Supplier<MadeService> constructor() {
    return MadeService::new;
  }

  Supplier<String> helper() {
    return LookupService::constant;
  }

  @SuppressWarnings("unchecked")
  private static Function<Object, String> keep(Function<LookupService, String> read) {
    return (Function<Object, String>) (Function<?, ?>) read;
  }
}
