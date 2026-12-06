//! Streaming structural budget shared with feed-rs' quick-xml decoding path.
//! This runs before feed-rs allocates its object model.

use std::io::Cursor;

use quick_xml::NsReader;
use quick_xml::XmlVersion;
use quick_xml::encoding::DecodingReader;
use quick_xml::events::Event;
use quick_xml::name::{QName, ResolveResult};

pub const MAX_INPUT: usize = 2 * 1024 * 1024;
pub const MAX_DEPTH: usize = 64;
pub const MAX_ELEMENTS: usize = 50_000;
pub const MAX_ATTRIBUTES_PER_ELEMENT: usize = 32;
pub const MAX_ATTRIBUTE_BYTES_PER_ELEMENT: usize = 4 * 1024;
pub const MAX_ATTRIBUTE_VALUE: usize = 2 * 1024;
pub const MAX_NAMESPACES_PER_ELEMENT: usize = 16;
pub const MAX_NAMESPACES: usize = 1_024;
pub const MAX_ENTRIES: usize = 200;
pub const MAX_FIELD_TEXT: usize = 4 * 1024;
pub const MAX_IDENTIFIER_OR_URL: usize = 2 * 1024;
pub const MAX_TEXT_EVENT: usize = 64 * 1024;
pub const MAX_AGGREGATE_TEXT: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightError(pub &'static str);

#[derive(Debug, Default)]
struct Frame {
    name: Vec<u8>,
    field_limit: Option<usize>,
    field_bytes: usize,
}

fn fail(reason: &'static str) -> PreflightError {
    PreflightError(reason)
}

fn local_name(name: QName<'_>) -> &str {
    name.local_name().into_inner()
}

fn field_limit(local: &str) -> Option<usize> {
    match local {
        "title" | "summary" | "description" | "subtitle" | "source" => Some(MAX_FIELD_TEXT),
        "id" | "guid" | "link" | "url" => Some(MAX_IDENTIFIER_OR_URL),
        _ => None,
    }
}

fn checked_text(
    text: &str,
    frames: &mut [Frame],
    aggregate: &mut usize,
) -> Result<(), PreflightError> {
    let bytes = text.len();
    if bytes > MAX_TEXT_EVENT {
        return Err(fail("individual text event exceeds 64 KiB"));
    }
    *aggregate = aggregate
        .checked_add(bytes)
        .ok_or_else(|| fail("text byte count overflow"))?;
    if *aggregate > MAX_AGGREGATE_TEXT {
        return Err(fail("aggregate decoded text exceeds 1 MiB"));
    }
    for frame in frames.iter_mut() {
        if let Some(limit) = frame.field_limit {
            frame.field_bytes = frame
                .field_bytes
                .checked_add(bytes)
                .ok_or_else(|| fail("field byte count overflow"))?;
            if frame.field_bytes > limit {
                return Err(fail(
                    "logical title, summary, source, identifier or URL exceeds its limit",
                ));
            }
        }
    }
    Ok(())
}

fn resolved_namespace_ok(result: ResolveResult<'_>) -> bool {
    !matches!(result, ResolveResult::Unknown(_))
}

pub fn preflight(bytes: &[u8]) -> Result<(), PreflightError> {
    if bytes.len() > MAX_INPUT {
        return Err(fail("feed input exceeds 2 MiB"));
    }

    // Match feed-rs: NsReader over DecodingReader with XML 1.0 normalization.
    let mut reader = NsReader::from_reader(DecodingReader::new(Cursor::new(bytes)));
    // quick-xml 0.42.0 bounds the resolver's in-scope namespace copies. Keep
    // this aligned with feed-rs' resolver capacity; a lower, stricter binding
    // scope is a documented compatibility constraint.
    reader.resolver_mut().set_max_namespace_bindings(128);
    reader.config_mut().expand_empty_elements = true;
    reader.config_mut().trim_markup_names_in_closing_tags = true;
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::with_capacity(4096);
    let mut frames: Vec<Frame> = Vec::with_capacity(16);
    let mut elements = 0usize;
    let mut namespaces = 0usize;
    let mut entries = 0usize;
    let mut aggregate = 0usize;
    let mut roots = 0usize;

    loop {
        let (resolved, event) = reader
            .read_resolved_event_into(&mut buffer)
            .map_err(|_| fail("malformed or unsupported XML"))?;
        let is_empty_event = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(start) | Event::Empty(start) => {
                if !resolved_namespace_ok(resolved) {
                    return Err(fail("unbound element namespace prefix"));
                }
                if frames.is_empty() {
                    roots += 1;
                    if roots > 1 {
                        return Err(fail("multiple root elements"));
                    }
                }
                elements += 1;
                if elements > MAX_ELEMENTS {
                    return Err(fail("element count exceeds 50,000"));
                }
                if frames.len() + 1 > MAX_DEPTH {
                    return Err(fail("XML nesting exceeds depth 64"));
                }

                let mut attr_count = 0usize;
                let mut attr_bytes = 0usize;
                let mut local_namespaces = 0usize;
                for attr in start.attributes().with_checks(true) {
                    let attr = attr.map_err(|_| fail("malformed or duplicate attribute"))?;
                    attr_count += 1;
                    if attr_count > MAX_ATTRIBUTES_PER_ELEMENT {
                        return Err(fail("more than 32 attributes on an element"));
                    }
                    let raw_size = attr.key.as_ref().len().saturating_add(attr.value.len());
                    attr_bytes = attr_bytes.saturating_add(raw_size);
                    if attr.value.len() > MAX_ATTRIBUTE_VALUE {
                        return Err(fail("attribute value exceeds 2 KiB"));
                    }
                    if attr_bytes > MAX_ATTRIBUTE_BYTES_PER_ELEMENT {
                        return Err(fail("attribute bytes exceed 4 KiB on an element"));
                    }
                    let key = attr.key.as_ref();
                    let is_namespace = key == "xmlns" || key.starts_with("xmlns:");
                    if is_namespace {
                        local_namespaces += 1;
                        namespaces += 1;
                        if local_namespaces > MAX_NAMESPACES_PER_ELEMENT
                            || namespaces > MAX_NAMESPACES
                        {
                            return Err(fail("namespace declaration limit exceeded"));
                        }
                    } else {
                        let (attribute_ns, _) = reader.resolver().resolve_attribute(attr.key);
                        if !resolved_namespace_ok(attribute_ns) {
                            return Err(fail("unbound attribute namespace prefix"));
                        }
                    }
                    let normalized = attr
                        .normalized_value(XmlVersion::Implicit1_0)
                        .map_err(|_| fail("invalid attribute character reference"))?;
                    if normalized.len() > MAX_ATTRIBUTE_VALUE {
                        return Err(fail("decoded attribute value exceeds 2 KiB"));
                    }
                    if key == "href" || key == "url" || key == "id" {
                        if normalized.len() > MAX_IDENTIFIER_OR_URL {
                            return Err(fail("identifier or URL attribute exceeds 2 KiB"));
                        }
                    }
                }
                let local = local_name(start.name()).to_owned();
                if local == "item" || local == "entry" {
                    entries += 1;
                    if entries > MAX_ENTRIES {
                        return Err(fail("feed entry count exceeds 200"));
                    }
                }
                let frame = Frame {
                    field_limit: field_limit(&local),
                    name: local.into_bytes(),
                    field_bytes: 0,
                };
                frames.push(frame);
                if is_empty_event {
                    frames.pop();
                }
            }
            Event::End(end) => {
                let frame = frames
                    .pop()
                    .ok_or_else(|| fail("unexpected closing element"))?;
                if frame.name.as_slice() != local_name(end.name()).as_bytes() {
                    return Err(fail("mismatched closing element"));
                }
                let (end_ns, _) = reader.resolver().resolve_element(end.name());
                if !resolved_namespace_ok(end_ns) {
                    return Err(fail("unbound closing namespace prefix"));
                }
            }
            Event::Text(text) => {
                let value = text.xml_content(XmlVersion::Implicit1_0);
                // GeneralRef events are separate in quick-xml 0.42 and are counted below.
                checked_text(&value, &mut frames, &mut aggregate)?;
            }
            Event::CData(text) => {
                let value = text.xml_content(XmlVersion::Implicit1_0);
                checked_text(&value, &mut frames, &mut aggregate)?;
            }
            Event::GeneralRef(reference) => {
                let value = if let Some(character) = reference
                    .resolve_char_ref()
                    .map_err(|_| fail("invalid numeric character reference"))?
                {
                    if !xml10_character(character) {
                        return Err(fail("invalid XML 1.0 character reference"));
                    }
                    character.to_string()
                } else {
                    let name = reference.as_ref();
                    quick_xml::escape::resolve_predefined_entity(&name)
                        .ok_or_else(|| fail("custom or unknown entities are prohibited"))?
                        .to_owned()
                };
                checked_text(&value, &mut frames, &mut aggregate)?;
            }
            Event::DocType(_) => {
                return Err(fail("DOCTYPE and entity declarations are prohibited"));
            }
            Event::Eof => break,
            Event::Decl(decl) => {
                if let Some(version) = decl.version().ok() {
                    if version != "1.0" {
                        return Err(fail("only XML 1.0 is accepted"));
                    }
                }
            }
            _ => {}
        }
        buffer.clear();
    }
    if roots != 1 || !frames.is_empty() {
        return Err(fail("incomplete XML document"));
    }
    Ok(())
}

fn xml10_character(c: char) -> bool {
    matches!(c as u32, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_rss_and_atom_with_entities_and_namespaces_pass() {
        let rss = br#"<?xml version="1.0"?><rss version="2.0"><channel><title>A &amp; B &#x1F600;</title><item><title>Hi</title></item></channel></rss>"#;
        assert!(preflight(rss).is_ok());
        let atom = br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Feed</title><entry><id>x</id><title>Hi</title></entry></feed>"#;
        assert!(preflight(atom).is_ok());
        let prefixed = br#"<a:feed xmlns:a="http://www.w3.org/2005/Atom"><a:title>Feed</a:title><a:entry><a:id>x</a:id></a:entry></a:feed>"#;
        assert!(preflight(prefixed).is_ok());
        let utf8_bom = b"\xEF\xBB\xBF<rss><channel><title>Feed</title></channel></rss>";
        assert!(preflight(utf8_bom).is_ok());
    }

    #[test]
    fn dtd_custom_entities_and_unbound_prefixes_are_rejected() {
        for xml in [
            br#"<!DOCTYPE rss [<!ENTITY x "x">]><rss><channel/></rss>"#.as_slice(),
            br#"<rss><channel><title>&custom;</title></channel></rss>"#.as_slice(),
            br#"<z:rss/>"#.as_slice(),
        ] {
            assert!(preflight(xml).is_err(), "{xml:?}");
        }
        let amplification = format!("<r xmlns:p=\"{}\"/>", "x".repeat(MAX_INPUT - 32));
        assert!(amplification.len() <= MAX_INPUT);
        assert!(
            preflight(amplification.as_bytes()).is_err(),
            "namespace value is rejected after bounded input parsing"
        );
    }

    #[test]
    fn boundary_checks_cover_input_depth_elements_attributes_namespaces_entries_and_text() {
        let valid = format!("<rss>{}</rss>", "<x/>".repeat(MAX_ELEMENTS - 1));
        assert!(preflight(valid.as_bytes()).is_ok());
        let too_many_elements = format!("<rss>{}</rss>", "<x/>".repeat(MAX_ELEMENTS));
        assert!(preflight(too_many_elements.as_bytes()).is_err());
        let deep = format!(
            "{}x{}",
            "<x>".repeat(MAX_DEPTH + 1),
            "</x>".repeat(MAX_DEPTH + 1)
        );
        assert!(preflight(deep.as_bytes()).is_err());
        let too_many_attrs = format!(
            "<r {} />",
            (0..=MAX_ATTRIBUTES_PER_ELEMENT)
                .map(|i| format!("a{i}=\"x\" "))
                .collect::<String>()
        );
        assert!(preflight(too_many_attrs.as_bytes()).is_err());
        let attr = format!("<r a=\"{}\"/>", "x".repeat(MAX_ATTRIBUTE_VALUE + 1));
        assert!(preflight(attr.as_bytes()).is_err());
        let text = format!(
            "<rss><channel><title>{}</title></channel></rss>",
            "x".repeat(MAX_FIELD_TEXT + 1)
        );
        assert!(preflight(text.as_bytes()).is_err());
        assert!(preflight(&vec![b' '; MAX_INPUT + 1]).is_err());
        let max_depth = format!("{}x{}", "<x>".repeat(MAX_DEPTH), "</x>".repeat(MAX_DEPTH));
        assert!(preflight(max_depth.as_bytes()).is_ok());
        let max_entries = format!("<rss>{}</rss>", "<item/>".repeat(MAX_ENTRIES));
        assert!(preflight(max_entries.as_bytes()).is_ok());
        let too_many_entries = format!("<rss>{}</rss>", "<item/>".repeat(MAX_ENTRIES + 1));
        assert!(preflight(too_many_entries.as_bytes()).is_err());
        let mut exact_input = String::from("<rss><!--");
        exact_input.push_str(&"x".repeat(MAX_INPUT - "<rss><!----></rss>".len()));
        exact_input.push_str("--></rss>");
        assert_eq!(exact_input.len(), MAX_INPUT);
        assert!(preflight(exact_input.as_bytes()).is_ok());
        exact_input.push(' ');
        assert!(preflight(exact_input.as_bytes()).is_err());
    }

    #[test]
    fn attribute_byte_and_namespace_caps_pass_exactly_and_reject_one_over() {
        let at_attribute_bytes =
            format!("<r a=\"{}\" b=\"{}\"/>", "x".repeat(2047), "y".repeat(2047));
        assert!(preflight(at_attribute_bytes.as_bytes()).is_ok());
        let over_attribute_bytes =
            format!("<r a=\"{}\" b=\"{}\"/>", "x".repeat(2047), "y".repeat(2048));
        assert!(preflight(over_attribute_bytes.as_bytes()).is_err());
        let over_per_element = format!(
            "<r {} />",
            (0..=MAX_NAMESPACES_PER_ELEMENT)
                .map(|i| format!("xmlns:p{i}=\"u\" "))
                .collect::<String>()
        );
        assert!(preflight(over_per_element.as_bytes()).is_err());
        let declarations = |count: usize| -> String {
            (0..count)
                .map(|index| {
                    let mut child = String::from("<e");
                    for namespace in 0..MAX_NAMESPACES_PER_ELEMENT {
                        child.push_str(&format!(" xmlns:p{namespace}=\"urn:{index}:{namespace}\""));
                    }
                    child.push_str("/>");
                    child
                })
                .collect()
        };
        let exact = format!(
            "<r>{}</r>",
            declarations(MAX_NAMESPACES / MAX_NAMESPACES_PER_ELEMENT)
        );
        assert!(preflight(exact.as_bytes()).is_ok());
        let mut over = format!(
            "<r>{}</r>",
            declarations(MAX_NAMESPACES / MAX_NAMESPACES_PER_ELEMENT)
        );
        over.insert_str(over.len() - 4, "<e xmlns:extra=\"urn:extra\"/>");
        assert!(preflight(over.as_bytes()).is_err());
    }

    #[test]
    fn text_event_and_aggregate_decoded_text_caps_are_exact_and_cumulative() {
        let exact_event = format!("<r>{}</r>", "a".repeat(MAX_TEXT_EVENT));
        assert!(preflight(exact_event.as_bytes()).is_ok());
        let over_event = format!("<r>{}</r>", "a".repeat(MAX_TEXT_EVENT + 1));
        assert!(preflight(over_event.as_bytes()).is_err());
        let mut exact = String::from("<r>");
        for _ in 0..(MAX_AGGREGATE_TEXT / MAX_TEXT_EVENT) {
            exact.push_str(&"a".repeat(MAX_TEXT_EVENT));
            exact.push_str("<!--split-->");
        }
        exact.push_str("</r>");
        assert!(preflight(exact.as_bytes()).is_ok());
        exact.insert_str(exact.len() - 4, "b");
        assert!(preflight(exact.as_bytes()).is_err());
    }

    #[test]
    fn all_reading_fields_accept_the_exact_limit_and_reject_fragmented_overflow() {
        for name in [
            "title",
            "summary",
            "description",
            "source",
            "id",
            "guid",
            "link",
            "url",
        ] {
            let limit = if ["id", "guid", "link", "url"].contains(&name) {
                MAX_IDENTIFIER_OR_URL
            } else {
                MAX_FIELD_TEXT
            };
            let valid = format!("<r><{name}>{}</{name}></r>", "x".repeat(limit));
            assert!(
                preflight(valid.as_bytes()).is_ok(),
                "field at limit: {name}"
            );
            let invalid = format!("<r><{name}>{}<![CDATA[x]]></{name}></r>", "x".repeat(limit));
            assert!(
                preflight(invalid.as_bytes()).is_err(),
                "field beyond limit: {name}"
            );
        }
    }

    #[test]
    fn fragmented_text_and_cdata_are_cumulative() {
        let mut xml = String::from("<rss><channel><title>");
        for _ in 0..5 {
            xml.push_str(&format!(
                "{}<![CDATA[{}]]>",
                "a".repeat(500),
                "b".repeat(500)
            ));
        }
        xml.push_str("</title></channel></rss>");
        assert!(preflight(xml.as_bytes()).is_err());
    }

    #[test]
    fn malformed_truncated_and_invalid_encoding_are_rejected() {
        assert!(preflight(b"<rss><channel>").is_err());
        assert!(preflight(b"<rss>\xff</rss>").is_err());
    }
}
