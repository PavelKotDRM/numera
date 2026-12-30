//! Validation constraints use the same catalog as runtime dispatch and the desktop controls.
use crate::*;
use serde_json::{Value, json};

fn context_schema(kind: Kind, locale: Locale, form: Form) -> Value {
    let mut props = serde_json::Map::new();
    for field in context_fields(kind, locale, form) {
        let mut spec =
            json!({"type":"string","minLength":1,"maxLength":limits::field_bytes(&field.field)});
        if !field.allowed.is_empty() {
            spec["enum"] = json!(field.allowed);
        }
        props.insert(field.field, spec);
    }
    let mut schema = json!({"type":"object","properties":props,"additionalProperties":false});
    if props.contains_key("animacy") {
        schema["dependentSchemas"] = json!({
            "animacy":{"required":["case"],"properties":{"case":{"const":"accusative"}}}
        });
    }
    if props.contains_key("number") {
        schema["not"] =
            json!({"required":["number","gender"],"properties":{"number":{"const":"plural"}}});
    }
    schema
}

fn rules(kind: Kind, locale: Locale) -> Value {
    let all = forms(kind, locale, Direction::Render);
    let inverse = forms(kind, locale, Direction::Parse);
    let active = json!({"properties":{"locale":{"const":locale},"kind":{"const":kind}}});
    if all.is_empty() {
        return json!({"if":active,"then":false});
    }
    let mut alternatives = Vec::new();
    for form in &all {
        let mut condition = json!({"properties":{"form":{"const":form}}});
        // Omitted form signifies 'words'; properties alone also matches an absent key.
        if *form != Form::Words {
            condition["required"] = json!(["form"]);
        }
        alternatives.push(json!({
            "if":condition,"then":{"properties":{"context":context_schema(kind,locale,*form)}}
        }));
    }
    let parse = if inverse.is_empty() {
        Value::Bool(false)
    } else {
        json!({"properties":{"form":{"enum":inverse},"input":{"type":"string"}}})
    };
    alternatives.push(json!({
        "if":{"required":["direction"],"properties":{"direction":{"const":"parse"}}},
        "then":parse
    }));
    json!({
        "if":active,
        "then":{"properties":{"form":{"enum":all}},"allOf":alternatives}
    })
}

pub(crate) fn request() -> Value {
    let mut schema = json!(schemars::schema_for!(Request));
    let mut conditions = vec![
        json!({"if":{"properties":{"kind":{"enum":Kind::ALL.iter().copied().filter(|k| k.supports_notation()).collect::<Vec<_>>()},
                                    "form":{"not":{"enum":["ordinal","mixed"]}}}},
               "else":{"properties":{"syntax":{"type":"null"}}}}),
        json!({"if":{"required":["float"],"properties":{"float":{"type":"object"}}},
               "then":{"properties":{"input":{"type":"object"}}}}),
        json!({"if":{"properties":{"input":{"type":"object"}}},
               "then":{"properties":{"kind":{"enum":["decimal","unit","currency","percent"]}}}}),
    ];
    for &locale in Locale::ALL {
        for &kind in Kind::ALL {
            conditions.push(rules(kind, locale));
        }
    }
    schema["allOf"] = Value::Array(conditions);
    schema["properties"]["context"]["maxProperties"] = json!(limits::FIELDS);
    schema["properties"]["input"]["maxLength"] = json!(limits::INPUT_BYTES);
    schema["properties"]["input"]["minimum"] = json!(i64::MIN);
    schema["properties"]["input"]["maximum"] = json!(i64::MAX);
    schema
}
