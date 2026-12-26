import pRetry from 'p-retry';
import { Kafka } from 'kafkajs';
import { OptimisticLockVersionMismatchError } from 'typeorm';

declare const prisma: any, mutex: any, stripe: any, orderRepo: any, url: string, producer: any, httpClient: any;

export async function transaction() {
  await prisma.$transaction(async (tx) => {
    await tx.order.create({});
    await fetch(url);
  });
  await prisma.$transaction(async () => {
    await fetch(url);
  });
}

export async function lock() {
  await mutex.runExclusive(async () => {
    await httpClient.post(url);
  });
}

export async function retried() {
  await pRetry(() => prisma.$executeRaw`INSERT INTO orders (id) VALUES (1)`);
  await pRetry(() => prisma.$executeRaw`UPDATE orders SET paid = true`);
}

export async function conflict(order: any) {
  const options = { shouldRetry: (error: unknown) => error instanceof OptimisticLockVersionMismatchError };
  await pRetry(async () => orderRepo.save(order), options);
  await pRetry(async () => {
    await orderRepo.manager.refresh(order);
    return orderRepo.save(order);
  }, options);
}

const events = new Kafka({}).producer();

export async function dual(order: any) {
  await orderRepo.save(order);
  await events.send({ messages: [order] });
}
