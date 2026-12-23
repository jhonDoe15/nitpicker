import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import jakarta.persistence.EntityManager;

class Calls {
    interface NoteClient {
        Object fetchNote();
    }

    void builders(List<String> urls) {
        for (String url : urls) {
            HttpClient.newBuilder();
        }
    }

    void sends(HttpClient client, List<HttpRequest> requests) throws Exception {
        for (HttpRequest request : requests) {
            client.send(request, HttpResponse.BodyHandlers.ofString());
        }
    }

    void finds(EntityManager entityManager, List<Long> ids) {
        for (Long id : ids) {
            entityManager.find(Object.class, id);
        }
    }

    void chained(EntityManager entityManager, List<String> texts) {
        for (String text : texts) {
            entityManager.createNativeQuery(text).getResultList();
        }
    }

    void detached(EntityManager entityManager, List<String> texts) {
        for (String text : texts) {
            entityManager.isOpen();
        }
    }

    void own(NoteClient client, List<String> texts) {
        for (String text : texts) {
            client.fetchNote();
        }
    }

    void kept(EntityManager entityManager, List<String> texts) {
        for (String text : texts) {
            var query = entityManager.createNativeQuery(text);
            query.executeUpdate();
        }
    }
}
