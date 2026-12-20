//! Hardened `.avrolayout` XML parser using `quick-xml`.

use std::collections::BTreeMap;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::error::LayoutError;
use crate::types::{KeyCode, KeySlot, LayoutDefinition, LayoutMetadata, SlotKind};

/// Maximum allowed `.avrolayout` XML payload size (10 MiB).
pub const MAX_LAYOUT_XML_BYTES: usize = 10 * 1024 * 1024;

/// Maximum allowed XML element nesting depth in `.avrolayout` files.
pub const MAX_XML_DEPTH: usize = 32;

/// Maximum allowed key element nodes under `<KeyData>` in `.avrolayout` files.
pub const MAX_LAYOUT_KEY_NODES: usize = 1024;

/// Parses an `.avrolayout` XML string (v5, or migrates v4 key names) into a [`LayoutDefinition`].
///
/// Enforces XXE/DTD rejection (`<!DOCTYPE` / `<!ENTITY`), [`MAX_LAYOUT_XML_BYTES`],
/// [`MAX_XML_DEPTH`], and [`MAX_LAYOUT_KEY_NODES`].
pub fn parse_avrolayout_xml(id: &str, xml: &str) -> Result<LayoutDefinition, LayoutError> {
    if xml.len() > MAX_LAYOUT_XML_BYTES {
        return Err(LayoutError::XmlParse(format!(
            "layout XML exceeds maximum size of {MAX_LAYOUT_XML_BYTES} bytes (got {} bytes)",
            xml.len()
        )));
    }

    reject_dtd_and_entities_outside_cdata(xml)?;

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut stack: Vec<String> = Vec::new();
    let mut avro_version_raw: Option<String> = None;
    let mut metadata = LayoutMetadata::default();
    let mut raw_keys: Vec<(String, String)> = Vec::new();

    let mut current_cdata = String::new();
    let mut current_text = String::new();
    let mut current_has_cdata = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                stack.push(tag);
                if stack.len() > MAX_XML_DEPTH {
                    return Err(LayoutError::XmlParse(format!(
                        "XML nesting depth exceeds maximum of {MAX_XML_DEPTH}"
                    )));
                }
                current_cdata.clear();
                current_text.clear();
                current_has_cdata = false;
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if stack.last().map(String::as_str) == Some("KeyData") {
                    push_raw_key(&mut raw_keys, tag, String::new())?;
                }
            }
            Ok(Event::CData(e)) => {
                current_has_cdata = true;
                let text = std::str::from_utf8(e.as_ref()).map_err(|err| {
                    LayoutError::XmlParse(format!("invalid UTF-8 in CDATA: {err}"))
                })?;
                current_cdata.push_str(&decode_html_entities(text));
            }
            Ok(Event::Text(e)) => {
                if !current_has_cdata {
                    let raw = std::str::from_utf8(e.as_ref()).map_err(|err| {
                        LayoutError::XmlParse(format!("invalid UTF-8 in XML text: {err}"))
                    })?;
                    current_text.push_str(&decode_html_entities(raw));
                }
            }
            Ok(Event::DocType(_)) => {
                return Err(LayoutError::XmlParse(
                    "DOCTYPE declarations are forbidden in .avrolayout files".into(),
                ));
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let popped = stack.pop();
                if popped.as_deref() != Some(tag.as_str()) {
                    return Err(LayoutError::XmlParse(format!(
                        "mismatched closing tag </{tag}>"
                    )));
                }

                let value = if current_has_cdata {
                    std::mem::take(&mut current_cdata)
                } else {
                    // Outside CDATA, ignore pure XML indentation whitespace when empty.
                    let raw = std::mem::take(&mut current_text);
                    if raw.chars().all(|c| c.is_whitespace()) && raw.contains('\n') {
                        String::new()
                    } else {
                        raw
                    }
                };

                let parent = stack.last().map(String::as_str);
                if parent == Some("Layout") {
                    match tag.as_str() {
                        "AvroKeyboardVersion" => avro_version_raw = Some(value.trim().to_owned()),
                        "LayoutName" => metadata.name = value.trim().to_owned(),
                        "LayoutVersion" => metadata.version = value.trim().to_owned(),
                        "DeveloperName" => metadata.developer = value.trim().to_owned(),
                        "DeveloperComment" => metadata.comment = value.trim().to_owned(),
                        _ => {}
                    }
                } else if parent == Some("KeyData") {
                    push_raw_key(&mut raw_keys, tag, value)?;
                }

                current_cdata.clear();
                current_text.clear();
                current_has_cdata = false;
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(LayoutError::XmlParse(format!(
                    "malformed XML at byte {}: {err}",
                    reader.error_position()
                )));
            }
            _ => {}
        }
    }

    if !stack.is_empty() {
        return Err(LayoutError::XmlParse(format!(
            "unclosed XML element(s): {}",
            stack.join(", ")
        )));
    }

    let version_str = avro_version_raw.ok_or_else(|| {
        LayoutError::UnsupportedVersion("missing <AvroKeyboardVersion> element".into())
    })?;

    let is_v4 = match version_str.as_str() {
        "5" => {
            metadata.avro_version = 5;
            false
        }
        "4" => {
            metadata.avro_version = 4;
            true
        }
        other => {
            return Err(LayoutError::UnsupportedVersion(other.to_owned()));
        }
    };

    let mut keys: BTreeMap<KeyCode, KeySlot> = BTreeMap::new();
    for (raw_tag, value) in raw_keys {
        let normalized_tag = if is_v4 && !raw_tag.to_ascii_lowercase().starts_with("num") {
            if raw_tag.starts_with("Key_") {
                raw_tag
            } else {
                format!("Key_{raw_tag}")
            }
        } else {
            raw_tag
        };

        if let Some((key_code, slot_kind)) = KeyCode::from_xml_tag(&normalized_tag) {
            let entry = keys.entry(key_code).or_default();
            let slot_val = if value.is_empty() { None } else { Some(value) };
            match slot_kind {
                SlotKind::Normal => entry.normal = slot_val,
                SlotKind::Shift => entry.shift = slot_val,
                SlotKind::AltGr => entry.alt_gr = slot_val,
                SlotKind::ShiftAltGr => entry.shift_alt_gr = slot_val,
            }
        }
    }

    Ok(LayoutDefinition {
        id: id.to_owned(),
        metadata,
        keys,
    })
}

fn reject_dtd_and_entities_outside_cdata(xml: &str) -> Result<(), LayoutError> {
    let mut rest = xml;
    while !rest.is_empty() {
        if let Some(cdata_start) = rest.find("<![CDATA[") {
            let before = &rest[..cdata_start];
            check_forbidden_dtd_tokens(before)?;
            let after_start = &rest[cdata_start + 9..];
            if let Some(cdata_end) = after_start.find("]]>") {
                rest = &after_start[cdata_end + 3..];
            } else {
                return Err(LayoutError::XmlParse("unterminated CDATA section".into()));
            }
        } else {
            check_forbidden_dtd_tokens(rest)?;
            break;
        }
    }
    Ok(())
}

fn check_forbidden_dtd_tokens(segment: &str) -> Result<(), LayoutError> {
    let upper = segment.to_ascii_uppercase();
    if upper.contains("<!DOCTYPE") || upper.contains("<!ENTITY") {
        return Err(LayoutError::XmlParse(
            "DOCTYPE/ENTITY declarations are forbidden in .avrolayout files".into(),
        ));
    }
    Ok(())
}

/// Decodes standard XML/HTML entities (`&apos;`, `&quot;`, `&lt;`, `&gt;`, `&amp;`, `&#...;`, `&#x...;`).
pub fn decode_html_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let token = &after_amp[..semi_idx];
            if let Some(decoded) = decode_entity_token(token) {
                out.push_str(&decoded);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn decode_entity_token(token: &str) -> Option<String> {
    match token {
        "apos" => Some("'".into()),
        "quot" => Some("\"".into()),
        "lt" => Some("<".into()),
        "gt" => Some(">".into()),
        "amp" => Some("&".into()),
        _ if token.starts_with("#x") || token.starts_with("#X") => {
            u32::from_str_radix(&token[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        }
        _ if token.starts_with('#') => token[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        _ => None,
    }
}

fn push_raw_key(
    raw_keys: &mut Vec<(String, String)>,
    tag: String,
    value: String,
) -> Result<(), LayoutError> {
    raw_keys.push((tag, value));
    if raw_keys.len() > MAX_LAYOUT_KEY_NODES {
        return Err(LayoutError::XmlParse(format!(
            "layout key node count exceeds maximum of {MAX_LAYOUT_KEY_NODES}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap_layout_xml(body: &str) -> String {
        format!(
            "<Layout><AvroKeyboardVersion>5</AvroKeyboardVersion><LayoutName>Test</LayoutName>{body}</Layout>"
        )
    }

    #[test]
    fn rejects_excessive_xml_nesting_depth() {
        // Depth 32 (Layout -> 31 nested <N> tags) must succeed.
        let mut ok_body = String::new();
        for _ in 0..31 {
            ok_body.push_str("<N>");
        }
        for _ in 0..31 {
            ok_body.push_str("</N>");
        }
        let ok_xml = wrap_layout_xml(&ok_body);
        assert!(parse_avrolayout_xml("depth-ok", &ok_xml).is_ok());

        // Depth 33 (Layout -> 32 nested <N> tags) must fail with XmlParse.
        let mut bad_body = String::new();
        for _ in 0..32 {
            bad_body.push_str("<N>");
        }
        for _ in 0..32 {
            bad_body.push_str("</N>");
        }
        let bad_xml = wrap_layout_xml(&bad_body);
        assert!(matches!(
            parse_avrolayout_xml("depth-bad", &bad_xml),
            Err(LayoutError::XmlParse(_))
        ));
    }

    #[test]
    fn rejects_excessive_key_nodes() {
        let mut ok_keys = String::from("<KeyData>");
        for _ in 0..MAX_LAYOUT_KEY_NODES {
            ok_keys.push_str("<Key_A_Normal>ক</Key_A_Normal>");
        }
        ok_keys.push_str("</KeyData>");
        assert!(parse_avrolayout_xml("keys-ok", &wrap_layout_xml(&ok_keys)).is_ok());

        let mut too_many_end_keys = String::from("<KeyData>");
        for _ in 0..=MAX_LAYOUT_KEY_NODES {
            too_many_end_keys.push_str("<Key_A_Normal>ক</Key_A_Normal>");
        }
        too_many_end_keys.push_str("</KeyData>");
        assert!(matches!(
            parse_avrolayout_xml("keys-bad-end", &wrap_layout_xml(&too_many_end_keys)),
            Err(LayoutError::XmlParse(_))
        ));

        let mut too_many_empty_keys = String::from("<KeyData>");
        for _ in 0..=MAX_LAYOUT_KEY_NODES {
            too_many_empty_keys.push_str("<Key_A_Normal/>");
        }
        too_many_empty_keys.push_str("</KeyData>");
        assert!(matches!(
            parse_avrolayout_xml("keys-bad-empty", &wrap_layout_xml(&too_many_empty_keys)),
            Err(LayoutError::XmlParse(_))
        ));
    }
}
