package shop.state;

import java.util.AbstractCollection;
import java.util.Collection;
import org.springframework.stereotype.Component;
import org.springframework.web.context.request.RequestContextHolder;
import org.springframework.web.context.request.WebRequest;
import shop.gone.Gone;
import shop.gone.GoneBase;
import shop.gone.GoneMarker;

abstract class MissingSuperclass extends Gone implements Collection<Object> {}

abstract class MissingInterface extends AbstractCollection<Object> implements GoneMarker {}

abstract class MissingAncestor extends MissingSuperclass {}

abstract class LoadedBag extends AbstractCollection<Object> {}

abstract class MissingRequest extends GoneBase implements WebRequest {}

abstract class LoadedRequest implements WebRequest {}

@Component
class Unloadable {
  private MissingSuperclass superclass;
  private MissingInterface marked;
  private MissingAncestor ancestor;
  private LoadedBag bag;
  private Object unloaded;
  private Object loaded;

  void hold() {
    Object attributes = RequestContextHolder.getRequestAttributes();
    superclass.add(attributes);
    marked.add(attributes);
    ancestor.add(attributes);
    bag.add(attributes);
  }

  void keep(MissingRequest request) {
    unloaded = request;
  }

  void keep(LoadedRequest request) {
    loaded = request;
  }
}
