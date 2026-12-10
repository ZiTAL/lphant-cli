//! Lphant `config.xml`.
//!
//! Layout (same in 1.01 and 3.51):
//!
//! ```xml
//! <?xml version="1.0"?>
//! <lphantKernel version="0.02">
//!   <properties>
//!     <property key="MaxConnections" value="140" type="int" />
//!     <property key="TempFolders" type="string[]">
//!       <entry>/tmp/Lphant/Temp</entry>
//!     </property>
//!   </properties>
//! </lphantKernel>
//! ```

use std::fmt;
use std::path::Path;

use quick_xml::events::Event;
use quick_xml::Reader;
use quick_xml::XmlVersion;

/// Typed value of a configuration property.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i32),
    UInt(u32),
    Short(i16),
    UShort(u16),
    Float(f32),
    String(String),
    StringArray(Vec<String>),
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Bool(_) => "bool",
            Self::Int(_) => "int",
            Self::UInt(_) => "uint",
            Self::Short(_) => "short",
            Self::UShort(_) => "ushort",
            Self::Float(_) => "float",
            Self::String(_) => "string",
            Self::StringArray(_) => "string[]",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Property {
    pub key: String,
    /// Original type attribute (`enum` is kept distinct from `string`).
    pub ty: String,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub version: String,
    pub properties: Vec<Property>,
}

#[derive(Debug)]
pub struct ConfigError(pub String);

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn new(version: impl Into<String>) -> Self {
        Self {
            version: version.into(),
            properties: Vec::new(),
        }
    }

    pub fn parse(xml: &str) -> Result<Self, ConfigError> {
        let mut reader = Reader::from_str(xml);
        reader.config_mut().trim_text(true);

        let mut config = Self::new("0.02");
        let mut current: Option<Property> = None;

        let mut entry: Option<String> = None;

        loop {
            let event = reader
                .read_event()
                .map_err(|error| ConfigError(error.to_string()))?;

            match event {
                Event::Start(element) => match element.name().as_ref() {
                    "lphantKernel" => {
                        for attribute in element.attributes() {
                            let attribute =
                                attribute.map_err(|error| ConfigError(error.to_string()))?;
                            if attribute.key.as_ref() == "version" {
                                config.version = attribute
                                    .normalized_value(XmlVersion::Implicit1_0)
                                    .map_err(|error| ConfigError(error.to_string()))?
                                    .into_owned();
                            }
                        }
                    }
                    "property" => current = Some(parse_property(&element)?),
                    "entry" => entry = Some(String::new()),
                    _ => {}
                },
                Event::Empty(element) => {
                    if element.name().as_ref() == "property" {
                        config.properties.push(parse_property(&element)?);
                    }
                }
                Event::Text(text) => {
                    if let Some(entry) = entry.as_mut() {
                        entry.push_str(&text.xml10_content());
                    }
                }
                Event::GeneralRef(reference) => {
                    if let Some(entry) = entry.as_mut() {
                        let name = reference.into_inner();
                        entry.push_str(&resolve_reference(name.as_ref()));
                    }
                }
                Event::End(element) => match element.name().as_ref() {
                    "entry" => {
                        if let (Some(text), Some(property)) = (entry.take(), current.as_mut()) {
                            if let Value::StringArray(entries) = &mut property.value {
                                entries.push(text);
                            }
                        }
                    }
                    "property" => {
                        if let Some(property) = current.take() {
                            config.properties.push(property);
                        }
                    }
                    _ => {}
                },
                Event::Eof => break,
                _ => {}
            }
        }

        Ok(config)
    }

    pub fn parse_file(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let xml = std::fs::read_to_string(path).map_err(|error| ConfigError(error.to_string()))?;
        Self::parse(&xml)
    }

    pub fn to_xml(&self) -> String {
        let mut out = String::new();
        out.push_str("<?xml version=\"1.0\"?>\n");
        out.push_str(&format!(
            "<lphantKernel version=\"{}\">\n",
            escape_attribute(&self.version)
        ));
        out.push_str("  <properties>\n");

        for property in &self.properties {
            match &property.value {
                Value::StringArray(entries) => {
                    out.push_str(&format!(
                        "    <property key=\"{}\" type=\"{}\">\n",
                        escape_attribute(&property.key),
                        escape_attribute(&property.ty)
                    ));
                    for entry in entries {
                        out.push_str(&format!("      <entry>{}</entry>\n", escape_text(entry)));
                    }
                    out.push_str("    </property>\n");
                }
                value => {
                    out.push_str(&format!(
                        "    <property key=\"{}\" value=\"{}\" type=\"{}\" />\n",
                        escape_attribute(&property.key),
                        escape_attribute(&value_to_string(value)),
                        escape_attribute(&property.ty)
                    ));
                }
            }
        }

        out.push_str("  </properties>\n</lphantKernel>\n");
        out
    }

    pub fn write_file(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        std::fs::write(path, self.to_xml())
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.properties
            .iter()
            .find(|property| property.key == key)
            .map(|property| &property.value)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.get(key)? {
            Value::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_int(&self, key: &str) -> Option<i32> {
        match self.get(key)? {
            Value::Int(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_uint(&self, key: &str) -> Option<u32> {
        match self.get(key)? {
            Value::UInt(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_short(&self, key: &str) -> Option<i16> {
        match self.get(key)? {
            Value::Short(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_ushort(&self, key: &str) -> Option<u16> {
        match self.get(key)? {
            Value::UShort(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_float(&self, key: &str) -> Option<f32> {
        match self.get(key)? {
            Value::Float(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get_string(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn get_string_array(&self, key: &str) -> Option<&[String]> {
        match self.get(key)? {
            Value::StringArray(values) => Some(values),
            _ => None,
        }
    }

    pub fn set(&mut self, key: &str, ty: &str, value: Value) {
        if let Some(property) = self
            .properties
            .iter_mut()
            .find(|property| property.key == key)
        {
            property.ty = ty.to_string();
            property.value = value;
        } else {
            self.properties.push(Property {
                key: key.to_string(),
                ty: ty.to_string(),
                value,
            });
        }
    }
}

fn parse_property(element: &quick_xml::events::BytesStart<'_>) -> Result<Property, ConfigError> {
    let mut key = String::new();
    let mut ty = String::new();
    let mut raw_value = None;

    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| ConfigError(error.to_string()))?;
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|error| ConfigError(error.to_string()))?
            .into_owned();

        match attribute.key.as_ref() {
            "key" => key = value,
            "type" => ty = value,
            "value" => raw_value = Some(value),
            _ => {}
        }
    }

    let value = match ty.as_str() {
        "string[]" => Value::StringArray(Vec::new()),
        _ => parse_value(&ty, raw_value.as_deref().unwrap_or("")),
    };

    Ok(Property { key, ty, value })
}

fn parse_value(ty: &str, raw: &str) -> Value {
    match ty {
        "bool" => Value::Bool(matches!(raw, "True" | "true" | "1")),
        "int" => Value::Int(raw.parse().unwrap_or(0)),
        "uint" => Value::UInt(raw.parse().unwrap_or(0)),
        "short" => Value::Short(raw.parse().unwrap_or(0)),
        "ushort" => Value::UShort(raw.parse().unwrap_or(0)),
        "float" => Value::Float(raw.parse().unwrap_or(0.0)),
        _ => Value::String(raw.to_string()),
    }
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::Bool(value) => if *value { "True" } else { "False" }.to_string(),
        Value::Int(value) => value.to_string(),
        Value::UInt(value) => value.to_string(),
        Value::Short(value) => value.to_string(),
        Value::UShort(value) => value.to_string(),
        Value::Float(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::StringArray(values) => values.join(";"),
    }
}

fn resolve_reference(reference: &str) -> String {
    match reference {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        _ if reference.starts_with("#x") || reference.starts_with("#X") => {
            u32::from_str_radix(&reference[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(String::from)
                .unwrap_or_else(|| format!("&{reference};"))
        }
        _ if reference.starts_with('#') => reference[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_else(|| format!("&{reference};")),
        _ => format!("&{reference};"),
    }
}

fn escape_attribute(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

fn escape_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_lphant_351_config() {
        let xml = include_str!("../tests/fixtures/lphant351-config.xml");
        let config = Config::parse(xml).unwrap();

        assert_eq!(config.version, "0.02");
        assert_eq!(config.get_bool("OSigEnabled"), Some(false));
        assert_eq!(config.get_bool("WebInterfaceEnabled"), Some(false));
        assert_eq!(config.get_int("MaxConnections"), Some(140));
        assert_eq!(config.get_float("MaxDownloadRate"), Some(55.0));
        assert_eq!(config.get_string("Language"), Some("en-US"));
        // enum values are stored as strings but keep their `type`.
        assert_eq!(config.get_string("CompressionMethod"), Some("Zip"));
        assert_eq!(
            config
                .get_string_array("TempFolders")
                .map(|entries| entries.len()),
            Some(1)
        );
        assert!(config.properties.len() >= 50);
    }

    #[test]
    fn round_trip() {
        let mut config = Config::new("0.02");
        config.set("A", "bool", Value::Bool(true));
        config.set("B", "string", Value::String("x & <y> \"z\"".to_string()));
        config.set(
            "C",
            "string[]",
            Value::StringArray(vec!["/a b/".to_string(), "/c&d/".to_string()]),
        );
        config.set("D", "enum", Value::String("Zip".to_string()));

        let xml = config.to_xml();
        let parsed = Config::parse(&xml).unwrap();

        assert_eq!(parsed.get_bool("A"), Some(true));
        assert_eq!(parsed.get_string("B"), Some("x & <y> \"z\""));
        assert_eq!(
            parsed.get_string_array("C").unwrap(),
            &["/a b/".to_string(), "/c&d/".to_string()]
        );
        assert_eq!(parsed.get_string("D"), Some("Zip"));
    }

    #[test]
    fn missing_key_returns_none() {
        let config =
            Config::parse("<lphantKernel version=\"0.02\"><properties/></lphantKernel>").unwrap();
        assert_eq!(config.get_bool("nope"), None);
    }
}
