import type { Declaration, Parameter } from './method-headers.mts';

const INPUT_ANNOTATIONS = new Set([
  'RequestParam',
  'RequestHeader',
  'RequestBody',
  'RequestPart',
  'PathVariable',
  'MatrixVariable',
  'CookieValue',
  'ModelAttribute',
  'Payload',
  'Header',
  'Headers',
  'PathParam',
  'QueryParam',
  'HeaderParam',
  'FormParam',
  'CookieParam',
  'MatrixParam',
  'BeanParam',
  'RequestPayload',
  'XPathParam',
  'QueryValue',
  'Body',
  'Part',
  'RequestBean',
  'RestQuery',
  'RestHeader',
  'RestPath',
  'RestForm',
  'RestCookie',
  'RestMatrix',
]);
const LISTENER_ANNOTATIONS = new Set([
  'KafkaListener',
  'KafkaHandler',
  'RabbitListener',
  'RabbitHandler',
  'JmsListener',
  'SqsListener',
  'SnsListener',
  'PulsarListener',
  'StreamListener',
  'MessageMapping',
  'SubscribeMapping',
  'ServiceActivator',
  'Incoming',
]);
const HANDLER_ANNOTATIONS = new Set([
  'RequestMapping',
  'GetMapping',
  'PostMapping',
  'PutMapping',
  'PatchMapping',
  'DeleteMapping',
  'GET',
  'POST',
  'PUT',
  'PATCH',
  'DELETE',
  'Get',
  'Post',
  'Put',
  'Patch',
  'Delete',
]);
const INPUT_TYPES = new Set([
  'HttpServletRequest',
  'ServletRequest',
  'HttpServletRequestWrapper',
  'MultipartHttpServletRequest',
  'WebRequest',
  'NativeWebRequest',
  'ServerHttpRequest',
  'ServerRequest',
  'ServerWebExchange',
  'HttpHeaders',
  'HttpEntity',
  'RequestEntity',
  'MultipartFile',
  'UriInfo',
  'RoutingContext',
  'ConsumerRecord',
  'ConsumerRecords',
]);
const NOT_TEXT_TYPES = new Set(
  [
    'int long short byte double float boolean char Integer Long Short Byte Double Float Boolean Number',
    'BigDecimal BigInteger UUID Instant LocalDate LocalDateTime OffsetDateTime ZonedDateTime Duration Locale',
    'Acknowledgment Channel Consumer Session Model ModelMap BindingResult Errors Principal Authentication',
    'HttpServletResponse ServletResponse ServerHttpResponse HttpSession SessionStatus RedirectAttributes',
    'Pageable Sort StreamObserver MessageHeaders',
  ]
    .join(' ')
    .split(' '),
);
const MESSAGE_PACKAGES =
  '(?:org\\.springframework\\.(?:messaging|amqp\\.core|web\\.socket)|jakarta\\.jms|javax\\.jms)';
const MESSAGE_IMPORT = new RegExp(
  `^[ \\t]*import[ \\t]+${MESSAGE_PACKAGES}\\.(?:\\*|(?:Text)?Message)[ \\t]*(?:;[ \\t]*)?$`,
  'mu',
);
const QUALIFIED_MESSAGE = new RegExp(`${MESSAGE_PACKAGES}\\.(?:Text)?Message\\b`, 'u');
const FUNCTIONAL_BEAN = /\b(?:Consumer|Function|BiFunction|BiConsumer)\s*</u;
const BROKER_HEADERS = /\bKafkaHeaders\.|\bAmqpHeaders\.|\bJmsHeaders\./u;

function isMessageType(parameter: Parameter, source: string): boolean {
  return (
    (parameter.type === 'Message' || parameter.type === 'TextMessage') &&
    (MESSAGE_IMPORT.test(source) || QUALIFIED_MESSAGE.test(parameter.text))
  );
}

function carriesText(parameter: Parameter): boolean {
  return !(NOT_TEXT_TYPES.has(parameter.type) || BROKER_HEADERS.test(parameter.raw));
}

function isEntryPoint(declaration: Declaration): boolean {
  return (
    declaration.annotations.some(
      (name) => LISTENER_ANNOTATIONS.has(name) || HANDLER_ANNOTATIONS.has(name),
    ) || declaration.parameters.some((parameter) => parameter.type === 'StreamObserver')
  );
}

/** Parameters of a declaration that hold text read from a request or a message. */
export function inputParameters(declaration: Declaration, source: string): string[] {
  const entry = isEntryPoint(declaration);
  return declaration.parameters
    .filter(
      (parameter) =>
        carriesText(parameter) &&
        (entry ||
          parameter.annotations.some((name) => INPUT_ANNOTATIONS.has(name)) ||
          INPUT_TYPES.has(parameter.type) ||
          isMessageType(parameter, source)),
    )
    .map(({ name }) => name);
}

/** Whether the declaration is a Spring Cloud Stream style bean whose lambdas receive messages. */
export function isFunctionalBinding(declaration: Declaration): boolean {
  return declaration.annotations.includes('Bean') && FUNCTIONAL_BEAN.test(declaration.returns);
}
