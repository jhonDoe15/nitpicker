package p;

import io.awspring.cloud.sqs.annotation.SqsListener;
import org.springframework.amqp.rabbit.annotation.RabbitListener;
import org.springframework.jms.annotation.JmsListener;
import org.springframework.kafka.annotation.KafkaListener;

public class Inbox {
    static final String ORDERS = "orders";

    @KafkaListener(topics = ORDERS)
    public void order(String body) {}

    @KafkaListener(topics = "${app.audit:audit}")
    public void audit(String body) {}

    @KafkaListener(topics = "paused", autoStartup = "false")
    public void paused(String body) {}

    @JmsListener(destination = "mailbox")
    public void mail(String body) {}

    @SqsListener("uploads")
    public void upload(String body) {}

    @RabbitListener(queues = "jobs")
    public void job(String body) {}
}
