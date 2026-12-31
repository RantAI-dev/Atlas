//! Reads an API description and makes bodies that fit it.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use utoipa_axum::router::OpenApiRouter;

use crate::AppState;

pub(super) const NOBODY: &str = "00000000-0000-7000-8000-000000000000";

pub(super) struct Operation {
    pub(super) method: String,
    pub(super) path: String,
    body: Option<Value>,
}

impl Operation {
    /// Its address for the record with this id.
    pub(super) fn at(&self, id: &str) -> String {
        self.path.replace("{id}", id)
    }
}

pub(super) struct Api {
    description: Value,
    pub(super) operations: Vec<Operation>,
}

impl Api {
    pub(super) fn read(router: OpenApiRouter<AppState>) -> Self {
        let (_, openapi) = router.split_for_parts();
        let description = serde_json::to_value(openapi).unwrap();
        let mut operations = Vec::new();
        for (path, methods) in description["paths"].as_object().unwrap() {
            for (method, operation) in methods.as_object().unwrap() {
                let body = operation.pointer("/requestBody/content/application~1json/schema");
                operations.push(Operation {
                    method: method.to_uppercase(),
                    path: path.clone(),
                    body: body.cloned(),
                });
            }
        }
        Self {
            description,
            operations,
        }
    }

    /// The operations on one record: `/v1/vms/{id}`, `/v1/vms/{id}/start`.
    pub(super) fn on_a_record(&self) -> impl Iterator<Item = &Operation> {
        self.operations.iter().filter(|one| one.path.contains('{'))
    }

    /// The operations that make a record: a POST on a collection.
    pub(super) fn creating(&self) -> impl Iterator<Item = &Operation> {
        self.operations
            .iter()
            .filter(|one| one.method == "POST" && !one.path.contains('{') && one.body.is_some())
            .filter(|one| one.path != super::SESSION)
    }

    pub(super) fn has(&self, method: &str, path: &str) -> bool {
        self.operations
            .iter()
            .any(|one| one.method == method && one.path == path)
    }

    /// A body that fits, or none when the operation takes none. `number` makes two of them different.
    pub(super) fn body(&self, operation: &Operation, number: usize, made: &Made) -> Option<Value> {
        let schema = operation.body.as_ref()?;
        Some(self.sample("", schema, number, made))
    }

    /// The fields that the body must have.
    pub(super) fn required<'a>(&'a self, operation: &'a Operation) -> Vec<&'a str> {
        let schema = operation.body.as_ref().map(|body| self.resolve(body));
        let names = schema.and_then(|schema| schema["required"].as_array());
        names
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    fn resolve<'a>(&'a self, schema: &'a Value) -> &'a Value {
        let target = schema["$ref"]
            .as_str()
            .and_then(|name| name.strip_prefix('#'));
        if let Some(target) = target {
            return self.resolve(self.description.pointer(target).unwrap());
        }
        let choices = schema["oneOf"]
            .as_array()
            .or_else(|| schema["anyOf"].as_array());
        match choices.and_then(|all| all.iter().find(|one| one["type"] != "null")) {
            Some(choice) => self.resolve(choice),
            None => schema,
        }
    }

    /// A value that fits the schema. `made` has the records that a field like `imageId` can name.
    fn sample(&self, field: &str, schema: &Value, number: usize, made: &Made) -> Value {
        let schema = self.resolve(schema);
        if let Some(value) = schema.get("example").or_else(|| schema["enum"].get(0)) {
            return value.clone();
        }
        let types = schema["type"].to_string();
        if types.contains("object") {
            let fields = schema["properties"].as_object().into_iter().flatten();
            return fields
                .map(|(name, field)| (name.clone(), self.sample(name, field, number, made)))
                .collect();
        }
        if types.contains("string") {
            return json!(match schema["format"].as_str() {
                Some("date") => "2099-01-01".to_owned(),
                Some("date-time") => "2099-01-01T00:00:00.000Z".to_owned(),
                Some("uuid") => made.id_for(field),
                _ => {
                    let length = schema["minLength"].as_u64().unwrap_or(1).max(3);
                    let length = usize::try_from(length).unwrap();
                    format!("{number:a>length$}")
                }
            });
        }
        match () {
            () if types.contains("array") => json!([]),
            () if types.contains("boolean") => json!(false),
            () => schema.get("minimum").cloned().unwrap_or(json!(1)),
        }
    }
}

/// One record of the first project for each collection: `/v1/vms` and its id.
#[derive(Default)]
pub(super) struct Made(pub(super) BTreeMap<String, String>);

impl Made {
    fn id_for(&self, field: &str) -> String {
        let name = field.trim_end_matches("Id").to_lowercase();
        let found = self.0.iter().find(|(path, _)| {
            let collection = path.rsplit('/').next().unwrap_or(path).replace('-', "");
            !name.is_empty() && collection.starts_with(name.trim_end_matches('y'))
        });
        found.map_or_else(|| NOBODY.to_owned(), |(_, id)| id.clone())
    }

    /// The address of the operation on the record that was made, if there is one.
    pub(super) fn path_of(&self, operation: &Operation) -> Option<String> {
        let (collection, _) = operation.path.split_once("/{")?;
        Some(operation.at(self.0.get(collection)?))
    }
}
