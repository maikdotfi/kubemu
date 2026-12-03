//! Encode the CRD additions to a gnostic OpenAPIv2 Document. Protobuf merges
//! repeated occurrences of a singular embedded message, so built-in paths and
//! definitions can be reused verbatim from the checked-in document.
use serde_json::Value;

#[derive(Default)]
struct Message(Vec<u8>);

impl Message {
    fn varint(&mut self, mut n: u64) {
        while n >= 128 {
            self.0.push(n as u8 | 128);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    fn bytes(&mut self, number: u32, bytes: &[u8]) {
        self.varint(u64::from(number) * 8 + 2);
        self.varint(bytes.len() as u64);
        self.0.extend_from_slice(bytes);
    }
    fn text(&mut self, number: u32, text: &str) {
        self.bytes(number, text.as_bytes());
    }
    fn integer(&mut self, number: u32, n: u64) {
        self.varint(u64::from(number) * 8);
        self.varint(n);
    }
    fn sub(&mut self, number: u32, child: Message) {
        self.bytes(number, &child.0);
    }
    fn wrap(number: u32, child: Message) -> Self {
        let mut msg = Self::default();
        msg.sub(number, child);
        msg
    }
    fn entry(&mut self, number: u32, key: &str, value: Message) {
        let mut pair = Self::default();
        pair.text(1, key);
        pair.sub(2, value);
        self.sub(number, pair);
    }
    fn extensions(&mut self, number: u32, v: &Value) {
        for (key, value) in v
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(k, _)| k.starts_with("x-"))
        {
            self.entry(number, key, any(value));
        }
    }
}

fn any(value: &Value) -> Message {
    // gnostic.Any.yaml accepts flow-style JSON as YAML.
    let mut m = Message::default();
    m.text(2, &value.to_string());
    m
}

fn schema(v: &Value) -> Message {
    let mut m = Message::default();
    for (number, field) in [
        (1, "$ref"),
        (2, "format"),
        (3, "title"),
        (4, "description"),
        (13, "pattern"),
    ] {
        if let Some(text) = v[field].as_str() {
            m.text(number, text);
        }
    }
    if let Some(value) = v.get("default") {
        m.sub(5, any(value));
    }
    for (number, field) in [(6, "multipleOf"), (7, "maximum"), (9, "minimum")] {
        if let Some(n) = v[field].as_f64() {
            m.varint(number * 8 + 1);
            m.0.extend_from_slice(&n.to_le_bytes());
        }
    }
    for (number, field) in [
        (8, "exclusiveMaximum"),
        (10, "exclusiveMinimum"),
        (16, "uniqueItems"),
    ] {
        if v[field] == true {
            m.integer(number, 1);
        }
    }
    for (number, field) in [
        (11, "maxLength"),
        (12, "minLength"),
        (14, "maxItems"),
        (15, "minItems"),
        (17, "maxProperties"),
        (18, "minProperties"),
    ] {
        if let Some(n) = v[field].as_u64() {
            m.integer(number, n);
        }
    }
    for name in v["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        m.text(19, name);
    }
    for val in v["enum"].as_array().into_iter().flatten() {
        m.sub(20, any(val));
    }
    if let Some(add) = v.get("additionalProperties") {
        let mut wrapped = Message::default();
        if let Some(b) = add.as_bool() {
            wrapped.integer(2, u64::from(b));
        } else {
            wrapped.sub(1, schema(add));
        }
        m.sub(21, wrapped);
    }
    if let Some(ty) = v["type"].as_str() {
        let mut item = Message::default();
        item.text(1, ty);
        m.sub(22, item);
    }
    if let Some(items) = v.get("items") {
        m.sub(23, Message::wrap(1, schema(items)));
    }
    if let Some(props) = v["properties"].as_object() {
        let mut properties = Message::default();
        for (name, prop) in props {
            properties.entry(1, name, schema(prop));
        }
        m.sub(25, properties);
    }
    m.extensions(31, v);
    m
}

fn path(v: &Value) -> Message {
    let mut p = Message::default();
    for (n, method) in [
        (2, "get"),
        (3, "put"),
        (4, "post"),
        (5, "delete"),
        (8, "patch"),
    ] {
        if let Some(op) = v.get(method) {
            let mut operation = Message::default();
            let response = &op["responses"]["200"];
            let mut res = Message::default();
            res.text(1, "OK");
            res.sub(2, Message::wrap(1, schema(&response["schema"])));
            let mut responses = Message::default();
            responses.entry(1, "200", Message::wrap(1, res));
            operation.sub(9, responses);
            operation.extensions(13, op);
            p.sub(n, operation);
        }
    }
    for param in v["parameters"].as_array().into_iter().flatten() {
        let mut sub = Message::default();
        sub.integer(1, 1);
        sub.text(2, "path");
        sub.text(4, param["name"].as_str().expect("path parameter"));
        sub.text(5, "string");
        p.sub(9, Message::wrap(1, Message::wrap(2, Message::wrap(4, sub))));
    }
    p
}

pub(super) fn document(delta: &Value) -> Vec<u8> {
    let mut m = Message(kubemu_api_types::OPENAPI_V2_PB.to_vec());
    let mut paths = Message::default();
    for (name, v) in delta["paths"].as_object().into_iter().flatten() {
        paths.entry(2, name, path(v));
    }
    m.sub(8, paths);
    let mut defs = Message::default();
    for (name, v) in delta["definitions"].as_object().into_iter().flatten() {
        defs.entry(1, name, schema(v));
    }
    m.sub(9, defs);
    m.0
}
