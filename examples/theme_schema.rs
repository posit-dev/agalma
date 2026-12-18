//! Print the JSON Schema for theme YAML documents to stdout — the
//! regeneration path for `schema/theme-yaml.schema.json`:
//!
//! ```sh
//! cargo run --example theme_schema --features yaml > schema/theme-yaml.schema.json
//! ```

fn main() {
    print!("{}", agalma::yaml::theme_schema_json());
}
