package shop.stale;

import org.springframework.boot.autoconfigure.SpringBootApplication;
import org.springframework.stereotype.Service;
import org.springframework.web.bind.annotation.PostMapping;
import org.springframework.web.bind.annotation.RequestBody;
import org.springframework.web.bind.annotation.RestController;

@SpringBootApplication
class App {}

@RestController
class Orders implements Left {
    public void ping() {}

    @PostMapping
    Mid create(@RequestBody Mid body, Left left) {
        left.ping();
        body.send();
        return body;
    }
}

class Base {
    void deliver() {}
}

@Service
class Mid extends Base {
    public Left left;
    public Rows rows;

    void send() {
        super.deliver();
    }
}

interface Top {
    void ping();
}

interface Left extends Top {}

interface Right extends Top {}

interface Rows extends Lines {}

interface Lines extends Iterable<String> {}

class Both implements Left, Right {
    public void ping() {}
}
