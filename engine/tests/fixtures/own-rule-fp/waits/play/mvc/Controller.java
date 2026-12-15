package play.mvc;

import java.util.concurrent.Future;

/** A web framework base class: await suspends the request until the future is complete. */
public abstract class Controller {
    protected static <T> T await(Future<T> future) {
        return null;
    }
}
