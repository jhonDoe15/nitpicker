package io;

import java.util.Optional;
import java.util.Set;

class K {
	interface Headers {
	}

	interface Partitioner<K, V> {
		Optional<Set<Integer>> partitions(String topic, K key, V value, int numPartitions);

		default Optional<Set<Integer>> partitions(String topic, K key, V value, Headers headers, int numPartitions) {
			return partitions(topic, key, value, numPartitions);
		}
	}

	void run() {
		final Partitioner<Integer, Void> left = new Partitioner<>() {
			@Override
			public Optional<Set<Integer>> partitions(final String topic, final Integer key, final Void value, final Headers headers, final int numPartitions) {
				return Optional.empty();
			}

			@Override
			public Optional<Set<Integer>> partitions(final String topic, final Integer key, final Void value, final int numPartitions) {
				return Optional.empty();
			}
		};
		final Partitioner<Integer, Void> right = new Partitioner<Integer, Void>() {
			@Override
			public Optional<Set<Integer>> partitions(final String topic, final Integer key, final Void value, final Headers headers, final int numPartitions) {
				return Optional.empty();
			}

			@Override
			public Optional<Set<Integer>> partitions(final String topic, final Integer key, final Void value, final int numPartitions) {
				return Optional.empty();
			}
		};
	}
}
