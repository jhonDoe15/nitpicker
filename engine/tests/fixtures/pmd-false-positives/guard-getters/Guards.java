import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class Guards {
  private static final Logger log = LoggerFactory.getLogger(Guards.class);
  private Request req;

  void run(java.util.List<String> list, Request request) {
    log.debug("handled {} items for {}", list.size(), request.getId());
    log.debug("in {}", getClass().getSimpleName());
    log.debug("owner {}", request.getOwner().getName());
    log.debug("field {} {}", this.req.getOwner().getName().length(), request.isOpen());
    log.debug("text {}", request.toString());
    log.debug("json {}", request.toJson());
    log.debug("deep {}", request.getOwner().toString());
    log.debug("built {}", "a" + request.getId());
    log.debug("formatted {}", String.format("%d", list.size()));
    log.debug("computed {}", request.summarize().getName());
    log.debug("looked {}", request.getOwner(list.size()).getName());
    log.debug("made {}", new Request().getId());
    log.debug("rendered {}", request.getMapper().getAsJsonString());
  }
}
