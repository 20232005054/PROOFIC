use js_sys::{Array, Float64Array, Uint8Array};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::JsValue;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedColumnData {
    pub id: Value,
    pub name: String,
    #[serde(rename = "type")]
    pub col_type: String,
    pub values: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ColumnSchema {
    pub id: Value,
    pub name: String,
    #[serde(rename = "type")]
    pub col_type: String,
    pub encoding: String,
    pub values_index: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatasetSchema {
    pub row_count: usize,
    pub columns: Vec<ColumnSchema>,
}

fn numeric_column_from_js(
    schema: &ColumnSchema,
    row_count: usize,
    numeric_columns: &Array,
    numeric_validity: &Array,
) -> Result<SharedColumnData, JsValue> {
    let values_ref = numeric_columns.get(schema.values_index as u32);
    if values_ref.is_undefined() {
        return Err(JsValue::from_str(&format!(
            "missing numeric column payload at index {} for '{}'",
            schema.values_index, schema.name
        )));
    }
    let validity_ref = numeric_validity.get(schema.values_index as u32);
    if validity_ref.is_undefined() {
        return Err(JsValue::from_str(&format!(
            "missing numeric validity payload at index {} for '{}'",
            schema.values_index, schema.name
        )));
    }

    let data = Float64Array::new(&values_ref);
    let validity = Uint8Array::new(&validity_ref);
    if data.length() as usize != row_count || validity.length() as usize != row_count {
        return Err(JsValue::from_str(&format!(
            "numeric column '{}' row count mismatch: expected {}, got data={} validity={}",
            schema.name,
            row_count,
            data.length(),
            validity.length()
        )));
    }

    let data_vec = data.to_vec();
    let validity_vec = validity.to_vec();
    let mut values = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        if validity_vec[idx] == 0 {
            values.push(Value::Null);
        } else {
            values.push(Value::from(data_vec[idx]));
        }
    }

    Ok(SharedColumnData {
        id: schema.id.clone(),
        name: schema.name.clone(),
        col_type: schema.col_type.clone(),
        values,
    })
}

fn string_column_from_js(
    schema: &ColumnSchema,
    row_count: usize,
    string_columns: &Array,
) -> Result<SharedColumnData, JsValue> {
    let values_ref = string_columns.get(schema.values_index as u32);
    if values_ref.is_undefined() {
        return Err(JsValue::from_str(&format!(
            "missing string column payload at index {} for '{}'",
            schema.values_index, schema.name
        )));
    }

    let values: Vec<Option<String>> = serde_wasm_bindgen::from_value(values_ref).map_err(|e| {
        JsValue::from_str(&format!(
            "failed to parse string column '{}' payload: {e}",
            schema.name
        ))
    })?;
    if values.len() != row_count {
        return Err(JsValue::from_str(&format!(
            "string column '{}' row count mismatch: expected {}, got {}",
            schema.name,
            row_count,
            values.len()
        )));
    }

    Ok(SharedColumnData {
        id: schema.id.clone(),
        name: schema.name.clone(),
        col_type: schema.col_type.clone(),
        values: values
            .into_iter()
            .map(|value| match value {
                Some(text) => Value::String(text),
                None => Value::Null,
            })
            .collect(),
    })
}

pub fn columns_from_bridged_js(
    schema_js: JsValue,
    numeric_columns: Array,
    numeric_validity: Array,
    string_columns: Array,
) -> Result<Vec<SharedColumnData>, JsValue> {
    let schema: DatasetSchema = serde_wasm_bindgen::from_value(schema_js)
        .map_err(|e| JsValue::from_str(&format!("invalid bridged dataset schema: {e}")))?;

    let mut columns = Vec::with_capacity(schema.columns.len());
    for column in &schema.columns {
        let rebuilt = match column.encoding.as_str() {
            "f64" => numeric_column_from_js(column, schema.row_count, &numeric_columns, &numeric_validity)?,
            "utf8" => string_column_from_js(column, schema.row_count, &string_columns)?,
            other => {
                return Err(JsValue::from_str(&format!(
                    "unsupported bridged encoding '{other}' for '{}'",
                    column.name
                )))
            }
        };
        columns.push(rebuilt);
    }

    Ok(columns)
}
