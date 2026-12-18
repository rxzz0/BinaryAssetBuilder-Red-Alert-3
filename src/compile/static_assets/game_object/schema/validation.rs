use super::super::super::{
    finite_number, percentage, sage_angle, sage_bool, sage_int, sage_time, sage_uint,
};
use super::{Schema, Shape, ShapeCache};
use crate::compile::{SAGE_NS, invalid, warning};
use roxmltree::Node;
use std::collections::{HashMap, HashSet};
use std::io;
use std::ops::Range;
use std::path::Path;

// SageDurationUnsignedInt is an unrestricted string. EA reads the integer
// prefix without scaling suffixes ("150ms" -> 150, "1.5s" -> 1).
fn duration_uint(raw: &str) -> u32 {
    let value = raw.trim_start();
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (digits, radix) = match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => (hex, 16),
        None => (digits, 10),
    };
    let end = digits
        .find(|ch: char| !ch.is_digit(radix))
        .unwrap_or(digits.len());
    if end == 0 {
        return 0;
    }
    match u32::from_str_radix(&digits[..end], radix) {
        Ok(n) if value.starts_with('-') => n.wrapping_neg(),
        Ok(n) => n,
        Err(_) => u32::MAX,
    }
}

impl Schema {
    pub(in crate::compile::static_assets) fn scalar_edits(
        &self,
        node: Node<'_, '_>,
        path: &Path,
        edits: &mut Vec<(Range<usize>, String)>,
    ) -> io::Result<()> {
        // Avoid building schema shapes for the usual decimal-only case.
        let candidate = |s: &str| {
            let v = s.trim();
            matches!(v, "True" | "False" | "0.0")
                || v.starts_with("0x")
                || (v.len() >= 10
                    && v.trim_start_matches(['-', '+'])
                        .bytes()
                        .all(|b| b.is_ascii_digit()))
        };
        // The name is only a fast prefilter. The resolved XSD type below
        // decides whether to rewrite a value for the binary encoder.
        let attr_candidate = |a: roxmltree::Attribute<'_, '_>| {
            candidate(a.value()) || self.integer_attributes.contains(a.name())
        };
        if !node.descendants().any(|n| {
            n.attributes().any(attr_candidate)
                || (n.is_text() && candidate(n.text().unwrap_or_default()))
        }) {
            return Ok(());
        }
        let Some((_, kind)) = self
            .assets
            .iter()
            .find(|(name, _)| name == node.tag_name().name())
        else {
            return Ok(());
        };
        let mut shapes = ShapeCache::new();
        let mut pending = vec![(node, kind.as_str())];
        let mut edit = |kind: &str, name: &str, raw: &str, range: Range<usize>| {
            let value = match kind {
                "SageInt" => sage_int(raw, name, path).map(|n| (n as i32).to_string()),
                "SageUnsignedInt" => sage_uint(raw, name, path).map(|n| n.to_string()),
                "SageUnsignedShort" => sage_uint(raw, name, path).map(|n| (n as u16).to_string()),
                "SageDurationUnsignedInt" => Ok(duration_uint(raw).to_string()),
                "SageBool" => sage_bool(raw, name, path).map(|n| (n != 0).to_string()),
                _ => return,
            };
            if let Ok(value) = value
                && value != raw
            {
                edits.push((range, value));
            }
        };
        while let Some((current, ty)) = pending.pop() {
            if !self.types.contains_key(ty) {
                continue;
            }
            if let Some(text) = current
                .first_child()
                .filter(|n| n.is_text() && n.next_sibling().is_none())
            {
                edit(
                    ty,
                    current.tag_name().name(),
                    text.text().unwrap_or_default(),
                    text.range(),
                );
            }
            let shape = self.cached_shape(&mut shapes, ty, path)?;
            for attr in current
                .attributes()
                .filter(|a| a.namespace().is_none() && attr_candidate(*a))
            {
                if let Some(field) = shape.fields.iter().find(|f| f.name == attr.name()) {
                    edit(&field.kind, attr.name(), attr.value(), attr.range_value());
                }
            }
            for child in current.children().filter(Node::is_element) {
                if let Some(field) = shape
                    .children
                    .iter()
                    .find(|f| f.name == child.tag_name().name())
                {
                    pending.push((child, field.kind.as_str()));
                }
            }
        }
        Ok(())
    }

    pub(in crate::compile) fn validate(
        &self,
        node: Node<'_, '_>,
        path: &Path,
    ) -> io::Result<Option<String>> {
        let Some((_, kind)) = self
            .assets
            .iter()
            .find(|(name, _)| *name == node.tag_name().name())
        else {
            return Ok(None);
        };
        let name = node.tag_name().name();
        let id = node.attribute("id").unwrap_or_default();
        let asset = format!("{name}:{id}");
        let mut validation = Validation {
            schema: self,
            path,
            asset: &asset,
            removals: Vec::new(),
            reported: HashSet::new(),
            shapes: ShapeCache::new(),
        };
        validation.check(node, kind, true)?;
        if validation.removals.is_empty() {
            return Ok(None);
        }
        let mut xml = node.document().input_text().to_owned();
        validation
            .removals
            .sort_unstable_by_key(|range| range.start);
        for range in validation.removals.into_iter().rev() {
            xml.replace_range(range, "");
        }
        Ok(Some(xml))
    }

    fn valid_value(&self, kind: &str, value: &str, depth: u8) -> bool {
        if depth == 64 {
            return false;
        }
        let value = value.trim();
        match kind {
            "xs:boolean" => matches!(value, "true" | "false" | "0" | "1"),
            "SageBool" => {
                value.eq_ignore_ascii_case("true")
                    || value.eq_ignore_ascii_case("false")
                    || matches!(value, "0" | "1")
            }
            "xs:byte" => value.parse::<i8>().is_ok(),
            "xs:short" => value.parse::<i16>().is_ok(),
            "xs:int" => value.parse::<i32>().is_ok(),
            "xs:long" | "xs:integer" => value.parse::<i64>().is_ok(),
            "xs:unsignedByte" => value.parse::<u8>().is_ok(),
            "xs:unsignedShort" => value.parse::<u16>().is_ok(),
            "xs:unsignedInt" => value.parse::<u32>().is_ok(),
            "xs:unsignedLong" | "xs:nonNegativeInteger" => value.parse::<u64>().is_ok(),
            "xs:float" | "xs:double" => {
                value.parse::<f64>().is_ok() || matches!(value, "INF" | "-INF")
            }
            "xs:decimal" => {
                value.parse::<f64>().is_ok_and(f64::is_finite) && !value.contains(['e', 'E'])
            }
            "SageReal" => finite_number(value, kind, Path::new("")).is_ok(),
            "SageInt" => sage_int(value, kind, Path::new("")).is_ok(),
            "SageDurationUnsignedInt" | "DurationUnsignedInt" => true,
            "SageUnsignedInt" => sage_uint(value, kind, Path::new("")).is_ok(),
            "Percentage" => percentage(value, kind, Path::new("")).is_ok(),
            "Angle" => sage_angle(value, kind, Path::new("")).is_ok(),
            "Time" => sage_time(value, kind, Path::new("")).is_ok(),
            "HashCode" => value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "InstanceId" => valid_instance_id(value),
            "AssetReference" => {
                let (name, ordinal) = value.split_once('\\').unwrap_or((value, ""));
                let (kind, name) = name.split_once(':').unwrap_or(("", name));
                (kind.is_empty() || valid_instance_id(kind))
                    && (name.is_empty() || valid_instance_id(name))
                    && ordinal.bytes().all(|byte| byte.is_ascii_digit())
            }
            "WeakReference" => value.is_empty() || valid_instance_id(value),
            "SageUnsignedShort" => match value.strip_prefix("0x") {
                Some(hex) => {
                    (1..=4).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
                }
                None => (1..=5).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()),
            },
            _ => {
                let Some(entry) = self.types.get(kind) else {
                    return true;
                };
                let length = || {
                    let mut item_type = entry;
                    for _ in 0..64 {
                        if item_type.list_item.is_some() {
                            return value.split_ascii_whitespace().count();
                        }
                        let Some(base) = item_type
                            .base
                            .as_ref()
                            .and_then(|base| self.types.get(base))
                        else {
                            break;
                        };
                        item_type = base;
                    }
                    value.chars().count()
                };
                if entry.length.is_some_and(|expected| length() != expected)
                    || entry.min_length.is_some_and(|minimum| length() < minimum)
                    || entry.min_value.is_some_and(|minimum| {
                        !value.parse::<f64>().is_ok_and(|value| value >= minimum)
                    })
                    || entry.max_value.is_some_and(|maximum| {
                        !value.parse::<f64>().is_ok_and(|value| value <= maximum)
                    })
                {
                    return false;
                }
                if !entry.enumerators.is_empty() {
                    return entry.enumerators.iter().any(|item| item == value);
                }
                if let Some(item) = &entry.list_item {
                    return value
                        .split_ascii_whitespace()
                        .all(|value| self.valid_value(item, value, depth + 1));
                }
                entry
                    .base
                    .as_deref()
                    .is_none_or(|base| self.valid_value(base, value, depth + 1))
            }
        }
    }
}

struct Validation<'a> {
    schema: &'a Schema,
    path: &'a Path,
    asset: &'a str,
    removals: Vec<Range<usize>>,
    reported: HashSet<String>,
    shapes: ShapeCache<'a>,
}

impl<'a> Validation<'a> {
    fn check(&mut self, node: Node<'_, '_>, kind: &'a str, required: bool) -> io::Result<()> {
        let element = node.tag_name().name();
        if !self
            .schema
            .valid_value(kind, &super::super::super::scalar_text(node), 0)
        {
            let issue = format!("Invalid value for element '{element}'");
            return self.reject(required, &issue, node.range());
        }
        if !self.schema.types.contains_key(kind) {
            return Ok(());
        }
        let shape = self
            .schema
            .cached_shape(&mut self.shapes, kind, self.path)?;
        for field in &shape.fields {
            if let Some(attribute) = node
                .attributes()
                .find(|attr| attr.namespace().is_none() && attr.name() == field.name)
            {
                if !self.schema.valid_value(&field.kind, attribute.value(), 0) {
                    let issue = format!(
                        "Invalid value '{}' for attribute '{}' on '{}'",
                        attribute.value(),
                        field.name,
                        element
                    );
                    // An optional resource list can be absent, but EA rejects a
                    // malformed member instead of dropping the whole list.
                    let unsigned_list = self
                        .schema
                        .types
                        .get(&field.kind)
                        .and_then(|kind| kind.list_item.as_deref())
                        == Some("SageUnsignedInt");
                    self.reject(
                        field.minimum > 0 || unsigned_list,
                        &issue,
                        attribute.range(),
                    )?;
                }
            } else if field.minimum > 0 {
                return Err(self.error(&format!(
                    "Missing required attribute '{}' on '{}'",
                    field.name, element
                )));
            }
        }
        self.check_children(node, &shape)
    }

    fn check_children(&mut self, node: Node<'_, '_>, shape: &Shape<'a>) -> io::Result<()> {
        let element = node.tag_name().name();
        let children = || {
            node.children()
                .filter(|child| child.tag_name().namespace() == Some(SAGE_NS))
        };
        let module_choice = shape.is_module_choice();
        let mut choices = 0;
        let mut counts = HashMap::<&str, usize>::new();
        for child in children() {
            let name = child.tag_name().name();
            let Some(field) = shape.children.iter().find(|field| field.name == name) else {
                if shape.choice && element == "Heuristic" {
                    return Err(
                        self.error(&format!("Unexpected heuristic '{name}' in '{element}'"))
                    );
                }
                if module_choice {
                    self.reject(
                        shape.choice_min > 0,
                        &format!("Unexpected module '{name}' in '{element}'"),
                        child.range(),
                    )?;
                }
                continue;
            };
            let count = counts.entry(name).or_default();
            *count += 1;
            choices += 1;
            if !shape.choice && *count > field.maximum {
                self.reject(
                    field.minimum > 0,
                    &format!("Too many '{}' elements in '{element}'", field.name),
                    child.range(),
                )?;
                continue;
            }
            if shape.choice && choices > shape.choice_max {
                self.reject(
                    shape.choice_min > 0,
                    &format!("Too many entries in '{element}'"),
                    child.range(),
                )?;
                continue;
            }
            let required = if shape.choice {
                shape.choice_min > 0
            } else {
                field.minimum > 0
            };
            self.check(child, &field.kind, required)?;
        }
        if shape.choice {
            if choices < shape.choice_min {
                return Err(self.error(&format!("Missing required entry in '{element}'")));
            }
            return Ok(());
        }
        for field in &shape.children {
            let count = counts.get(field.name.as_str()).copied().unwrap_or_default();
            if count < field.minimum {
                return Err(self.error(&format!(
                    "Missing required element '{}' in '{}'",
                    field.name, element
                )));
            }
        }
        Ok(())
    }

    fn reject(&mut self, required: bool, issue: &str, range: Range<usize>) -> io::Result<()> {
        if required {
            return Err(self.error(issue));
        }
        self.warn(issue);
        self.removals.push(range);
        Ok(())
    }

    fn warn(&mut self, issue: &str) {
        if self.reported.insert(issue.to_owned()) {
            warning(format_args!(
                "{issue} for '{}' in '{}'",
                self.asset,
                display_path(self.path)
            ));
        }
    }

    fn error(&self, issue: &str) -> io::Error {
        invalid(self.path, format!("{issue} for '{}'", self.asset))
    }
}

fn valid_instance_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

fn display_path(path: &Path) -> std::borrow::Cow<'_, str> {
    if let Some(path) = path.to_str().and_then(|path| path.strip_prefix(r"\\?\")) {
        return path.into();
    }
    path.to_string_lossy()
}

impl Shape<'_> {
    pub(in crate::compile::static_assets::game_object) fn is_module_choice(&self) -> bool {
        self.choice
            && !self.children.is_empty()
            && self
                .children
                .iter()
                .any(|field| field.kind.ends_with("ModuleData"))
    }
}
