//! `kinds/Kinds.java`: the kind of I/O a call does by itself, from the owner type and the method name.
pub mod imports;
mod literals;
pub mod sites;
pub mod summaries;
pub mod table;
mod targets;

use crate::java::bytecode::class::{ACC_STATIC, Method};
use crate::java::bytecode::descriptor;
use crate::java::effects::classes::index::{ACC_FINAL, ACC_PRIVATE, ClassIndex};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use table::{DATABASE, REMOTE};

const OBJECT_METHODS: &[&str] =
    &["toString", "hashCode", "equals", "getClass", "<init>", "<clinit>", "close", "finalize"];
const CLIENT_TYPES: &[&str] =
    &["Lorg/springframework/cloud/openfeign/FeignClient;", "Lorg/springframework/web/service/annotation/HttpExchange;"];
const MAPPER: &str = "Lorg/apache/ibatis/annotations/Mapper;";
const CLIENT_METHODS: &[&str] = &[
    "Lfeign/RequestLine;",
    "Lretrofit2/http/GET;",
    "Lretrofit2/http/POST;",
    "Lretrofit2/http/PUT;",
    "Lretrofit2/http/DELETE;",
    "Lretrofit2/http/PATCH;",
    "Lretrofit2/http/HEAD;",
    "Lretrofit2/http/HTTP;",
    "Lretrofit2/http/OPTIONS;",
    "Lorg/springframework/web/service/annotation/GetExchange;",
    "Lorg/springframework/web/service/annotation/PostExchange;",
    "Lorg/springframework/web/service/annotation/PutExchange;",
    "Lorg/springframework/web/service/annotation/DeleteExchange;",
    "Lorg/springframework/web/service/annotation/PatchExchange;",
    "Lorg/springframework/web/service/annotation/HttpExchange;",
];
const REDIS_TYPES: &[&str] = &[
    "RedisOperations",
    "RedisTemplate",
    "StringRedisTemplate",
    "ValueOperations",
    "HashOperations",
    "ListOperations",
    "SetOperations",
    "ZSetOperations",
    "Jedis",
    "UnifiedJedis",
    "JedisPooled",
    "JedisCluster",
    "RedisCommands",
    "RedisAdvancedClusterCommands",
];

pub struct Kinds {
    index: Rc<ClassIndex>,
    cache: RefCell<HashMap<String, Option<&'static str>>>,
}

/// The internal name of the first argument of a method descriptor when it is a class type.
pub fn first_object_argument(desc: &str) -> Option<&str> {
    descriptor::arguments(desc).first()?.strip_prefix('L')?.strip_suffix(';')
}

pub fn annotated(method: &Method, descs: &[&str]) -> bool {
    method
        .visible_annotations
        .iter()
        .chain(&method.invisible_annotations)
        .any(|annotation| descs.contains(&&*annotation.desc))
}

impl Kinds {
    pub fn new(index: Rc<ClassIndex>) -> Kinds {
        Kinds { index, cache: RefCell::default() }
    }

    /// `Kinds.direct`: database, remote or message when the call itself is I/O.
    pub fn direct(&self, owner: &str, name: &str, desc: &str) -> Option<&'static str> {
        if owner.starts_with('[') || OBJECT_METHODS.contains(&name) {
            return None;
        }
        let key = format!("{owner}.{name}{desc}");
        if let Some(known) = self.cache.borrow().get(&key) {
            return *known;
        }
        let kind = self.resolve(owner, name, desc);
        self.cache.borrow_mut().insert(key, kind);
        kind
    }

    /// Whether a call label (`Type.method()`) names a Redis client type.
    pub fn is_redis(&self, label: &str) -> bool {
        REDIS_TYPES.contains(&&label[..label.find('.').unwrap_or(0)])
    }

    pub fn is_repository(&self, owner: &str) -> bool {
        self.index.is_subtype(owner, "org/springframework/data/repository/Repository")
    }

    fn resolve(&self, owner: &str, name: &str, desc: &str) -> Option<&'static str> {
        if self.own_closed_body(owner, name, desc) {
            return None;
        }
        let listed =
            table::entries().iter().find(|entry| entry.matches(name) && self.index.is_subtype(owner, &entry.owner));
        listed
            .map(|entry| entry.kind)
            .or_else(|| self.declarative_client(owner, name, desc))
            .or_else(|| self.extension(owner, name, desc))
    }

    /// A `private`, `static` or `final` method with a body that a project class declares or inherits from one: the
    /// call runs that body whatever the class implements, so only what the body calls is I/O.
    fn own_closed_body(&self, owner: &str, name: &str, desc: &str) -> bool {
        let mut at: Arc<str> = Arc::from(owner);
        for _ in 0..12 {
            if !self.index.is_project(&at) {
                return false;
            }
            if let Some((declaring, method)) = self.index.declared(&at, name, desc) {
                let method = declaring.method(method);
                return method.access & (ACC_PRIVATE | ACC_STATIC | ACC_FINAL) != 0 && method.code.is_some();
            }
            let Some(parent) = self.index.node(&at).and_then(|node| node.class.super_name.clone()) else {
                return false;
            };
            at = parent;
        }
        false
    }

    /// A Kotlin extension function of a library (`...Kt`) on a client type.
    fn extension(&self, owner: &str, name: &str, desc: &str) -> Option<&'static str> {
        if !owner.ends_with("Kt") || self.index.is_project(owner) {
            return None;
        }
        let receiver = first_object_argument(desc)?;
        let listed =
            table::entries().iter().find(|entry| entry.allows(name) && self.index.is_subtype(receiver, &entry.owner));
        listed.map(|entry| entry.kind)
    }

    /// An interface a framework implements: a Feign or HTTP exchange client, a MyBatis mapper, or a method with a
    /// request annotation.
    fn declarative_client(&self, owner: &str, name: &str, desc: &str) -> Option<&'static str> {
        let header = self.index.header(owner);
        if !header.is_interface() {
            return None;
        }
        if CLIENT_TYPES.iter().any(|kind| header.annotated(kind)) {
            return Some(REMOTE);
        }
        if header.annotated(MAPPER) {
            return Some(DATABASE);
        }
        let node = self.index.library(owner)?;
        let method = node.class()?.methods.iter().find(|method| &*method.name == name && &*method.desc == desc)?;
        annotated(method, CLIENT_METHODS).then_some(REMOTE)
    }
}
