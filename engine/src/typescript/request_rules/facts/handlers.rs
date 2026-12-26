//! The parameters that NestJS fills from a request or a message.
use super::marks::{Decorator, Pipe, marks, used_pipe};
use super::written::{Form, Written, written};
use super::{FileFacts, place};
use crate::typescript::ParsedFile;
use oxc_ast::ast::{FormalParameter, MethodDefinition};
use oxc_span::GetSpan;

/// How a handler is reached, which says which pipes stand before it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// HTTP and GraphQL.
    Request,
    /// A microservice.
    Message,
    /// A websocket, which no pipe of the application reaches.
    Socket,
}

/// A handler parameter that NestJS fills from the request.
pub struct Bound {
    pub written: Written,
    pub place: (usize, usize),
    /// `ValidationPipe` stands on the parameter, the handler or the controller.
    pub has_pipe: bool,
    /// The decorators of the handler and the controller that are not NestJS's own, which may hold a pipe.
    pub wrappers: Vec<String>,
    pub transport: Transport,
    /// The class that declares the handler.
    pub owner: String,
    /// The handler and the position of the parameter.
    pub subject: String,
}

/// What a controller says about all its handlers.
pub struct Controller<'n> {
    pub name: &'n str,
    pub pipe: Pipe,
    pub wrappers: Vec<String>,
    pub type_parameters: Vec<&'n str>,
}

/// The transport a handler's own decorators name, unless it is one that is not read.
fn transport(own: &[Decorator]) -> Option<Transport> {
    let mut found = Transport::Request;
    for mark in own {
        match (mark.source.as_deref(), mark.name.as_str()) {
            (Some("@nestjs/websockets"), "SubscribeMessage") => found = Transport::Socket,
            (Some("@nestjs/microservices"), "MessagePattern" | "EventPattern") => found = Transport::Message,
            (Some("@nestjs/microservices"), "GrpcMethod" | "GrpcStreamMethod" | "GrpcStreamCall") => return None,
            _ => {}
        }
    }
    Some(found)
}

fn binds(mark: &Decorator, transport: Transport) -> Option<Transport> {
    match (mark.source.as_deref()?, mark.name.as_str()) {
        ("@nestjs/common", "Body" | "Query" | "Param") | ("@nestjs/graphql", "Args") => Some(transport),
        ("@nestjs/microservices", "Payload") => Some(Transport::Message),
        ("@nestjs/websockets", "MessageBody") => Some(Transport::Socket),
        _ => None,
    }
}

impl FileFacts {
    pub(super) fn handler(&mut self, parsed: &ParsedFile, method: &MethodDefinition, controller: &Controller) {
        let own = marks(parsed, &self.links, &method.decorators);
        let Some(transport) = transport(&own) else { return };
        let pipe = used_pipe(&own).max(controller.pipe);
        if pipe == Pipe::Nest && transport != Transport::Socket {
            self.piping.insert(controller.name.to_string());
        }
        let parameters = &method.value.params.items;
        let is_bare = parameters.iter().all(|parameter| parameter.decorators.is_empty());
        let name = method
            .key
            .static_name()
            .and_then(|name| name.as_str().map(String::from))
            .unwrap_or_default();
        let mut skipped = controller.type_parameters.clone();
        let declared = method.value.type_parameters.iter().flat_map(|list| &list.params);
        skipped.extend(declared.map(|one| one.name.name.as_str()));
        for (index, parameter) in parameters.iter().enumerate() {
            let message = match transport {
                Transport::Request => None,
                Transport::Message => Some(0),
                Transport::Socket => Some(1),
            };
            let found = match marks(parsed, &self.links, &parameter.decorators).as_slice() {
                [mark] => binds(mark, transport).map(|transport| (transport, mark.pipe)),
                [] if is_bare && message == Some(index) => Some((transport, Pipe::None)),
                _ => None,
            };
            let Some((transport, given)) = found else { continue };
            let pipe = pipe.max(given);
            if pipe == Pipe::Nest && transport != Transport::Socket {
                self.piping.insert(controller.name.to_string());
            }
            let Some(written) = self.typed(parameter, &skipped) else {
                continue;
            };
            if pipe == Pipe::Other {
                continue;
            }
            self.bound.push(Bound {
                written,
                place: place(parsed, parameter.pattern.span()),
                has_pipe: pipe == Pipe::Nest,
                wrappers: super::wrappers(&own)
                    .chain(controller.wrappers.iter().cloned())
                    .collect(),
                transport,
                owner: controller.name.to_string(),
                subject: format!("{}.{name}.{index}", controller.name),
            });
        }
    }

    /// The written type, unless it names a type parameter or a helper that is not the one of the language.
    fn typed(&self, parameter: &FormalParameter, type_parameters: &[&str]) -> Option<Written> {
        let found = written(&parameter.type_annotation.as_ref()?.type_annotation)?;
        let names: Vec<&str> = match &found.form {
            Form::One(name) | Form::List(name) => vec![name],
            Form::Mapped(_, base) => vec![&base.name],
            Form::Extended(names) | Form::Union(names) => names.iter().map(String::as_str).collect(),
        };
        let is_parameter = names.iter().any(|name| type_parameters.contains(name));
        let is_own = ["Partial", "Pick", "Omit", "Readonly", "Required"];
        let is_built = matches!(found.form, Form::Mapped(..) | Form::Extended(_));
        let has_own_helper =
            is_own.iter().any(|helper| self.links.imports.contains_key(*helper)) || (is_built && self.declares_helper);
        (!is_parameter && !has_own_helper).then_some(found)
    }
}
