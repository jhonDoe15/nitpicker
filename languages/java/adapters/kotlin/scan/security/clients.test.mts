import { describe, expect, it } from 'vitest';
import { type Check, type Ruled, lineOf, scanKotlinSource } from '../typed/typed-scan.mts';
import { foundWrappedLines } from '../typed/test-support/scan-found.mts';
import {
  httpWithoutTimeout as untypedHttpWithoutTimeout,
  unsafeDeserialization as untypedUnsafeDeserialization,
} from './clients.mts';

const httpWithoutTimeout: Check<Ruled> = untypedHttpWithoutTimeout;
const unsafeDeserialization: Check<Ruled> = untypedUnsafeDeserialization;

function found(check: Check<Ruled>, lines: string[]) {
  return foundWrappedLines(check, 'fun call(url: String, uri: URI) {', lines);
}

describe('httpWithoutTimeout', () => {
  it.each([
    ['a java.net.http request', ['val request = HttpRequest.newBuilder(uri).GET().build()']],
    [
      'a request over lines',
      [
        'val request = HttpRequest.newBuilder()',
        '    .uri(uri)',
        '    .header("Accept", "application/json")',
        '    .build()',
      ],
    ],
    [
      'an HttpURLConnection',
      [
        'val connection = URL(url).openConnection() as HttpURLConnection',
        'connection.connectTimeout = 5_000',
      ],
    ],
    [
      'a connection read at once',
      ['val body = URL(url).openConnection().getInputStream().readBytes()'],
    ],
    ['a URL read as text', ['val body = URL(url).readText()']],
    ['a URI read as a stream', ['val stream = uri.toURL().openStream()']],
    ['a plain RestTemplate', ['val template = RestTemplate()']],
    ['the default Apache client', ['val client = HttpClients.createDefault()']],
    ['the default async Apache client', ['val client = HttpAsyncClients.createMinimal()']],
    [
      'an Apache builder without a request config',
      ['val client = HttpClientBuilder.create().setMaxConnTotal(20).build()'],
    ],
    ['a JAX-RS client', ['val client = ClientBuilder.newClient().target(url)']],
    [
      'a request with a trailing comma',
      ['val request = HttpRequest.newBuilder(', '    uri,', ').build()'],
    ],
    [
      'a JAX-RS builder without a read timeout',
      ['val client = ClientBuilder.newBuilder().connectTimeout(2, TimeUnit.SECONDS).build()'],
    ],
  ])('flags %s', (_name, lines) => {
    expect(found(httpWithoutTimeout, lines)).toEqual([2]);
  });

  it.each([
    [
      'a request with a timeout',
      ['val request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(10)).GET().build()'],
    ],
    [
      'a builder kept for later',
      ['val builder = HttpRequest.newBuilder(uri)', 'builder.timeout(Duration.ofSeconds(10))'],
    ],
    [
      'a connection with timeouts',
      [
        'val connection = (URL(url).openConnection() as HttpURLConnection).apply {',
        '    connectTimeout = 5_000',
        '    readTimeout = 10_000',
        '}',
      ],
    ],
    [
      'a setter-style connection',
      [
        'val connection = URL(url).openConnection() as HttpURLConnection',
        'connection.setReadTimeout(10_000)',
      ],
    ],
    [
      'a class-path resource',
      [
        'val text = javaClass.getResource("/schema.json").readText()',
        'val stream = resourceUrl(url).openConnection()',
      ],
    ],
    ['a local file', ['val text = File(url).readText()']],
    [
      'OkHttp, which has default timeouts',
      [
        'val client = OkHttpClient.Builder().callTimeout(Duration.ofSeconds(10)).build()',
        'val plain = OkHttpClient()',
      ],
    ],
    [
      'Ktor with a timeout',
      ['val client = HttpClient(CIO) { install(HttpTimeout) { requestTimeoutMillis = 10_000 } }'],
    ],
    ['a RestTemplate from a factory', ['val template = RestTemplate(factory)']],
    [
      'a configured Apache client',
      ['val client = HttpClients.custom().setDefaultRequestConfig(config).build()'],
    ],
    [
      'an Apache client over a configured pool',
      ['val client = HttpAsyncClients.custom().setConnectionManager(pool).build()'],
    ],
    ['an Apache client builder handed on', ['val builder = HttpClients.custom()']],
    [
      'a JAX-RS client with a read timeout property',
      [
        'val client = ClientBuilder.newClient()',
        'client.property("jersey.config.client.readTimeout", 5_000)',
      ],
    ],
    [
      'a JAX-RS builder with a read timeout',
      ['val client = ClientBuilder.newBuilder().readTimeout(5, TimeUnit.SECONDS).build()'],
    ],
    [
      'a JAX-RS client handed to a helper',
      ['val client = ClientBuilder.newClient()', 'withTimeouts(client)'],
    ],
    [
      'an Apache client whose requests carry a config',
      ['val client = HttpClients.createDefault()', 'get.setConfig(deadline)'],
    ],
    [
      'a copied request, which keeps its timeout',
      ['val copy = HttpRequest.newBuilder(original, { _, _ -> true }).build()'],
    ],
  ])('passes %s', (_name, lines) => {
    expect(found(httpWithoutTimeout, lines)).toEqual([]);
  });
});

describe('unsafeDeserialization', () => {
  it.each([
    ['XMLDecoder', ['val value = XMLDecoder(input).readObject()']],
    ['Jackson default typing', ['mapper.enableDefaultTyping()']],
    [
      'a permissive type validator',
      ['mapper.activateDefaultTyping(LaissezFaireSubTypeValidator.instance)'],
    ],
    [
      'class names in the data',
      ['@JsonTypeInfo(use = JsonTypeInfo.Id.CLASS) val payload: Any? = null'],
    ],
    ['a serialization helper', ['val value = SerializationUtils.deserialize<Order>(bytes)']],
    ['Kryo without registration', ['kryo.isRegistrationRequired = false']],
  ])('flags %s', (_name, lines) => {
    expect(found(unsafeDeserialization, lines)).toEqual([2]);
  });

  it.each([
    ['kotlinx.serialization', ['val order = Json.decodeFromString<Order>(text)']],
    ['Jackson into a concrete type', ['val order = mapper.readValue<Order>(text)']],
    [
      'logical type names',
      ['@JsonTypeInfo(use = JsonTypeInfo.Id.NAME, property = "type") val payload: Event? = null'],
    ],
    [
      'a restricted type validator',
      [
        'mapper.activateDefaultTyping(BasicPolymorphicTypeValidator.builder().allowIfSubType("shop.").build())',
      ],
    ],
    ['Kryo with registration', ['kryo.isRegistrationRequired = true']],
    [
      'an import of the class id',
      ['import com.fasterxml.jackson.annotation.JsonTypeInfo.Id.CLASS'],
    ],
  ])('passes %s', (_name, lines) => {
    expect(found(unsafeDeserialization, lines)).toEqual([]);
  });
});

describe('a client built outside any block', () => {
  it('is reported when nothing in the file gives it a timeout', () => {
    const scanned = scanKotlinSource('val client = ClientBuilder.newClient()\n');

    expect(httpWithoutTimeout(scanned).map(({ offset }) => lineOf(scanned, offset))).toEqual([1]);
  });
});
