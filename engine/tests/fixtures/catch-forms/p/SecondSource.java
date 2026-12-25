package p;

import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

class SecondSource {
    private static final int DEFAULT_ERROR_LIMIT = 10;
    private static final Logger LOG = LoggerFactory.getLogger(SecondSource.class);
    private final Store store = new Store();
    private final Socket socket = new Socket();
    private String transform;
    private String name = "none";

    String returnsAGetter(String id) {
        try {
            return store.load(id);
        } catch (Exception e) {
            return store.getOrderFromDatabase(id);
        }
    }

    void assignsAGetter(String id) {
        try {
            transform = store.load(id);
        } catch (Exception e) {
            transform = getTransformByBruteForce(id);
        }
    }

    String keepsInALocal(String id) {
        try {
            return store.load(id);
        } catch (Exception e) {
            String order = store.loadFromReplica(id);
            return order;
        }
    }

    void closesWithAReason(String id) {
        try {
            store.load(id);
        } catch (Exception e) {
            LOG.error("failed", e);
            socket.close(1011);
        }
    }

    void aborts(String id) {
        try {
            store.load(id);
        } catch (Exception e) {
            socket.abort();
        }
    }

    void checksTheToken(String id) {
        try {
            store.load(id);
        } catch (Exception e) { // swallowed
            socket.throwIfCancelled();
        }
    }

    int returnsADefaultNamedAfterErrors(String id) {
        try {
            return store.load(id).length();
        } catch (Exception e) { // swallowed
            return DEFAULT_ERROR_LIMIT;
        }
    }

    void closesWithAHelper(String id) {
        try {
            store.load(id);
        } catch (Exception e) { // swallowed
            Sockets.close(socket);
        }
    }

    String readsAField(String id) {
        try {
            return store.load(id);
        } catch (Exception e) { // swallowed
            return getName();
        }
    }

    String readsAGetterWithoutArguments(String id) {
        try {
            return store.load(id);
        } catch (Exception e) { // swallowed
            return store.getFallback();
        }
    }

    void closesItself(String id) {
        try {
            store.load(id);
        } catch (Exception e) { // swallowed
            socket.close();
        }
    }

    void discardsAGetter(String id) {
        try {
            store.load(id);
        } catch (Exception e) { // swallowed
            getTransformByBruteForce(id);
        }
    }

    private static final int FAILED_STATUS = 2;
    private static final int NO_ERROR = 0;

    int returnsAFailureConstant(String id) {
        try {
            return store.load(id).length();
        } catch (Exception e) {
            LOG.error("failed", e);
            return FAILED_STATUS;
        }
    }

    int returnsNoError(String id) {
        try {
            return store.load(id).length();
        } catch (Exception e) { // swallowed
            LOG.error("failed", e);
            return NO_ERROR;
        }
    }

    String returnsTheWord(String id) {
        try {
            return store.load(id);
        } catch (Exception e) {
            LOG.error("failed", e);
            return "failed";
        }
    }

    String returnsNothingWrong(String id) {
        try {
            return store.load(id);
        } catch (Exception e) { // swallowed
            LOG.error("failed", e);
            return "no error";
        }
    }

    private String getName() {
        return name;
    }

    private String getTransformByBruteForce(String id) {
        return store.load(id);
    }

    static class Store {
        String load(String id) {
            return id;
        }

        String loadFromReplica(String id) {
            return id;
        }

        String getOrderFromDatabase(String id) {
            return id;
        }

        String getFallback() {
            return "none";
        }
    }

    static class Sockets {
        static void close(Socket socket) {
        }
    }

    static class Socket {
        void close() {
        }

        void close(int code) {
        }

        void abort() {
        }

        void throwIfCancelled() {
        }
    }
}
