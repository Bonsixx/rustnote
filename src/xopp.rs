use crate::model::*;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use quick_xml::Reader;
use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Write};
use std::path::Path;

#[derive(Debug)]
pub enum XoppError {
    Io(String),
    Xml(String),
}

impl std::fmt::Display for XoppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(s) => write!(f, "I/O: {s}"),
            Self::Xml(s) => write!(f, "XML: {s}"),
        }
    }
}

impl std::error::Error for XoppError {}

pub fn load_file(path: &Path) -> Result<Document, XoppError> {
    let f = File::open(path).map_err(|e| XoppError::Io(e.to_string()))?;
    let mut reader = BufReader::new(f);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|e| XoppError::Io(e.to_string()))?;

    let xml = if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut gz = GzDecoder::new(Cursor::new(&bytes));
        let mut out = String::new();
        gz.read_to_string(&mut out)
            .map_err(|e| XoppError::Io(format!("gzip decode failed: {e}")))?;
        out
    } else {
        // Fallback: allow uncompressed XML `.xopp`/`.xoj`
        String::from_utf8(bytes).map_err(|e| XoppError::Xml(format!("utf8 decode failed: {e}")))?
    };

    let mut doc = parse_xml(&xml)?;
    doc.filename = Some(path.to_path_buf());
    doc.dirty = false;
    Ok(doc)
}

pub fn save_file(doc: &Document, path: &Path) -> Result<(), XoppError> {
    let xml = serialize_xml(doc)?;
    let f = File::create(path).map_err(|e| XoppError::Io(e.to_string()))?;
    let mut gz = GzEncoder::new(f, Compression::default());
    gz.write_all(xml.as_bytes())
        .map_err(|e| XoppError::Io(e.to_string()))?;
    gz.finish().map_err(|e| XoppError::Io(e.to_string()))?;
    Ok(())
}

fn attr_map(e: &BytesStart<'_>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for a in e.attributes().flatten() {
        let k = a.key.as_ref().to_string();
        let v = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map(|c| c.to_string())
            .unwrap_or_else(|_| a.value.to_string());
        out.push((k, v));
    }
    out
}

fn get_attr<'a>(attrs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn parse_matrix(s: &str) -> Option<[f64; 6]> {
    let vals: Vec<f64> = s
        .split_whitespace()
        .filter_map(|t| t.parse::<f64>().ok())
        .collect();
    if vals.len() == 6 {
        Some([vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]])
    } else {
        None
    }
}

fn reconstruct_raw_start(tag: &str, attrs: &[(String, String)], empty: bool) -> String {
    let mut s = format!("<{tag}");
    for (k, v) in attrs {
        s.push(' ');
        s.push_str(k);
        s.push_str("=\"");
        s.push_str(&xml_escape_attr(v));
        s.push('"');
    }
    if empty {
        s.push_str("/>");
    } else {
        s.push('>');
    }
    s
}

fn xml_escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

fn decode_b64_clean(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    BASE64.decode(clean).unwrap_or_default()
}

pub fn parse_xml(xml: &str) -> Result<Document, XoppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut doc = Document {
        pages: Vec::new(),
        filename: None,
        title: String::new(),
        creator: "Rustnote 0.1.0".to_string(),
        file_version: 4,
        preview_b64: None,
        pdf_bg_path: None,
        pdf_bg_attached: false,
        dirty: false,
        next_page_id: 1,
    };

    enum State {
        Root,
        Title,
        Preview,
        Stroke {
            stroke: Stroke,
            pressures: Vec<f64>,
            buf: String,
        },
        Text {
            elem: TextElement,
            buf: String,
        },
        Image {
            rect: Rect,
            natural_size: Option<(f64, f64)>,
            matrix: Option<[f64; 6]>,
            buf: String,
        },
        Raw {
            tag: String,
            xml: String,
            depth: usize,
        },
    }

    let mut state = State::Root;
    let mut current_page: Option<Page> = None;
    let mut current_layer: Option<Layer> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let tag = e.name().as_ref().to_string();
                let attrs = attr_map(e);

                if let State::Raw { xml, depth, .. } = &mut state {
                    xml.push_str(&reconstruct_raw_start(&tag, &attrs, false));
                    *depth += 1;
                    buf.clear();
                    continue;
                }

                match tag.as_str() {
                    "xournal" | "mrwriter" => {
                        if let Some(c) = get_attr(&attrs, "creator") {
                            doc.creator = c.to_string();
                        } else if let Some(v) = get_attr(&attrs, "version") {
                            doc.creator = format!("Xournal {v}");
                        }
                        doc.file_version = get_attr(&attrs, "fileversion")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1);
                    }
                    "title" => state = State::Title,
                    "preview" => {
                        doc.preview_b64 = Some(String::new());
                        state = State::Preview;
                    }
                    "page" => {
                        let w = get_attr(&attrs, "width")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(A4_WIDTH);
                        let h = get_attr(&attrs, "height")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(A4_HEIGHT);
                        current_page = Some(Page {
                            id: doc.alloc_page_id(),
                            width: w,
                            height: h,
                            background: Background::default(),
                            bg_name: None,
                            layers: Vec::new(),
                            active_layer: 0,
                            revision: 1,
                        });
                    }
                    "background" => {
                        if let Some(p) = current_page.as_mut() {
                            apply_background(p, &mut doc, &attrs);
                        }
                    }
                    "layer" => {
                        let name = get_attr(&attrs, "name").map(|s| s.to_string());
                        current_layer = Some(Layer {
                            name,
                            visible: true,
                            elements: Vec::new(),
                        });
                    }
                    "stroke" => {
                        let (stroke, pressures) = start_stroke(&attrs);
                        state = State::Stroke {
                            stroke,
                            pressures,
                            buf: String::new(),
                        };
                    }
                    "text" => {
                        state = State::Text {
                            elem: start_text(&attrs),
                            buf: String::new(),
                        };
                    }
                    "image" => {
                        let (rect, natural_size, matrix) = start_image(&attrs);
                        state = State::Image {
                            rect,
                            natural_size,
                            matrix,
                            buf: String::new(),
                        };
                    }
                    "teximage" | "link" => {
                        state = State::Raw {
                            tag: tag.clone(),
                            xml: reconstruct_raw_start(&tag, &attrs, false),
                            depth: 1,
                        };
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                let tag = e.name().as_ref().to_string();
                let attrs = attr_map(e);

                if let State::Raw { xml, .. } = &mut state {
                    xml.push_str(&reconstruct_raw_start(&tag, &attrs, true));
                    buf.clear();
                    continue;
                }

                match tag.as_str() {
                    "background" => {
                        if let Some(p) = current_page.as_mut() {
                            apply_background(p, &mut doc, &attrs);
                        }
                    }
                    "layer" => {
                        if let Some(p) = current_page.as_mut() {
                            p.layers.push(Layer {
                                name: get_attr(&attrs, "name").map(|s| s.to_string()),
                                visible: true,
                                elements: Vec::new(),
                            });
                        }
                    }
                    "teximage" | "link" => {
                        if let Some(l) = current_layer.as_mut() {
                            l.elements.push(Element::Raw(RawXmlElement {
                                tag: tag.clone(),
                                raw_xml: reconstruct_raw_start(&tag, &attrs, true),
                            }));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref e)) => {
                let t = e.as_ref().to_string();
                match &mut state {
                    State::Title => doc.title.push_str(&t),
                    State::Preview => {
                        if let Some(p) = &mut doc.preview_b64 {
                            p.push_str(&t);
                        }
                    }
                    State::Stroke { buf, .. } => buf.push_str(&t),
                    State::Text { buf, .. } => buf.push_str(&t),
                    State::Image { buf, .. } => buf.push_str(&t),
                    State::Raw { xml, .. } => xml.push_str(&xml_escape_attr(&t)),
                    State::Root => {}
                }
            }
            Ok(Event::GeneralRef(ref e)) => {
                let resolved = match e.as_ref() {
                    "amp" => "&".to_string(),
                    "lt" => "<".to_string(),
                    "gt" => ">".to_string(),
                    "quot" => "\"".to_string(),
                    "apos" => "'".to_string(),
                    other => {
                        if let Some(hex) = other.strip_prefix("#x") {
                            u32::from_str_radix(hex, 16)
                                .ok()
                                .and_then(char::from_u32)
                                .map(|c| c.to_string())
                                .unwrap_or_default()
                        } else if let Some(dec) = other.strip_prefix('#') {
                            dec.parse::<u32>()
                                .ok()
                                .and_then(char::from_u32)
                                .map(|c| c.to_string())
                                .unwrap_or_default()
                        } else {
                            format!("&{other};")
                        }
                    }
                };
                match &mut state {
                    State::Title => doc.title.push_str(&resolved),
                    State::Text { buf, .. } => buf.push_str(&resolved),
                    State::Raw { xml, .. } => xml.push_str(&xml_escape_attr(&resolved)),
                    _ => {}
                }
            }
            Ok(Event::End(ref e)) => {
                let tag = e.name().as_ref().to_string();

                if let State::Raw {
                    tag: rtag,
                    xml,
                    depth,
                } = &mut state
                {
                    xml.push_str(&format!("</{tag}>"));
                    *depth -= 1;
                    if *depth == 0 {
                        let raw_tag = rtag.clone();
                        let raw_xml = std::mem::take(xml);
                        if let Some(l) = current_layer.as_mut() {
                            l.elements.push(Element::Raw(RawXmlElement {
                                tag: raw_tag,
                                raw_xml,
                            }));
                        }
                        state = State::Root;
                    }
                    buf.clear();
                    continue;
                }

                match tag.as_str() {
                    "title" | "preview" => state = State::Root,
                    "stroke" => {
                        if let State::Stroke {
                            mut stroke,
                            pressures,
                            buf: text,
                        } = std::mem::replace(&mut state, State::Root)
                        {
                            let coords: Vec<f64> = text
                                .split_whitespace()
                                .filter_map(|t| t.parse::<f64>().ok())
                                .collect();
                            let pair_count = coords.len() / 2;
                            let mut pts = Vec::with_capacity(pair_count);
                            for i in 0..pair_count {
                                let x = coords[2 * i];
                                let y = coords[2 * i + 1];
                                // Per XmlParser.cpp: last point has no pressure value
                                let p = if !pressures.is_empty() && i + 1 < pair_count {
                                    pressures.get(i).copied()
                                } else {
                                    None
                                };
                                pts.push(Point::new(x, y, p));
                            }
                            // Match LoadHandler: shrink if pressure buffer is shorter than coords - 1
                            if !pressures.is_empty() && pressures.len() + 1 < pts.len() {
                                pts.truncate(pressures.len() + 1);
                                if let Some(last) = pts.last_mut() {
                                    last.pressure = None;
                                }
                            }
                            if pts.len() >= 2 {
                                stroke.points = pts;
                                if let Some(l) = current_layer.as_mut() {
                                    l.elements.push(Element::Stroke(stroke));
                                }
                            }
                        }
                    }
                    "text" => {
                        if let State::Text {
                            mut elem,
                            buf: text,
                        } = std::mem::replace(&mut state, State::Root)
                        {
                            elem.text = text;
                            if let Some(l) = current_layer.as_mut() {
                                l.elements.push(Element::Text(elem));
                            }
                        }
                    }
                    "image" => {
                        if let State::Image {
                            rect,
                            natural_size,
                            matrix,
                            buf: b64,
                        } = std::mem::replace(&mut state, State::Root)
                        {
                            let data = decode_b64_clean(&b64);
                            if !data.is_empty() {
                                if let Some(l) = current_layer.as_mut() {
                                    l.elements.push(Element::Image(ImageElement {
                                        rect,
                                        data,
                                        natural_size,
                                        matrix,
                                    }));
                                }
                            }
                        }
                    }
                    "layer" => {
                        if let Some(l) = current_layer.take() {
                            if let Some(p) = current_page.as_mut() {
                                p.layers.push(l);
                            }
                        }
                    }
                    "page" => {
                        if let Some(mut p) = current_page.take() {
                            if p.layers.is_empty() {
                                p.layers.push(Layer::default());
                            }
                            p.active_layer = p.layers.len() - 1;
                            doc.pages.push(p);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(XoppError::Xml(format!("parse error: {e}"))),
            _ => {}
        }
        buf.clear();
    }

    if let Some(p) = &mut doc.preview_b64 {
        let trimmed = p.trim().to_string();
        if trimmed.is_empty() {
            doc.preview_b64 = None;
        } else {
            *p = trimmed;
        }
    }

    if doc.pages.is_empty() {
        let id = doc.alloc_page_id();
        doc.pages.push(Page::new(
            id,
            A4_WIDTH,
            A4_HEIGHT,
            Background::default(),
        ));
    }

    Ok(doc)
}

fn apply_background(page: &mut Page, doc: &mut Document, attrs: &[(String, String)]) {
    if let Some(n) = get_attr(attrs, "name") {
        page.bg_name = Some(n.to_string());
    }
    match get_attr(attrs, "type").unwrap_or("solid") {
        "pdf" => {
            let domain = get_attr(attrs, "domain").map(|s| s.to_string());
            let filename = get_attr(attrs, "filename").map(|s| s.to_string());
            if let Some(ref f) = filename {
                if doc.pdf_bg_path.is_none() {
                    doc.pdf_bg_path = Some(f.clone());
                    doc.pdf_bg_attached = domain.as_deref() == Some("attach");
                }
            }
            let page_no = get_attr(attrs, "pageno")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(1);
            page.background = Background::Pdf {
                page_no,
                domain,
                filename,
            };
        }
        "pixmap" => {
            let domain = get_attr(attrs, "domain").unwrap_or("absolute").to_string();
            let filename = get_attr(attrs, "filename").unwrap_or("").to_string();
            page.background = Background::Image { domain, filename };
        }
        _ => {
            let color = get_attr(attrs, "color")
                .map(Color::parse_xopp)
                .unwrap_or(Color::WHITE);
            let config = get_attr(attrs, "config").unwrap_or("").to_string();
            let style = get_attr(attrs, "style")
                .map(|st| SolidStyle::parse_xopp_with_config(st, &config))
                .unwrap_or(SolidStyle::Plain);
            page.background = Background::Solid {
                color,
                style,
                config,
            };
        }
    }
}

fn start_stroke(attrs: &[(String, String)]) -> (Stroke, Vec<f64>) {
    let tool = get_attr(attrs, "tool")
        .map(StrokeTool::parse_xopp)
        .unwrap_or(StrokeTool::Pen);
    let mut color = get_attr(attrs, "color")
        .map(Color::parse_xopp)
        .unwrap_or(Color::BLACK);
    if tool == StrokeTool::Highlighter && color.a == 255 {
        color.a = 0x7f;
    }

    let width_attr = get_attr(attrs, "width").unwrap_or("1");
    let mut w_iter = width_attr
        .split_whitespace()
        .filter_map(|t| t.parse::<f64>().ok());
    let width = w_iter.next().unwrap_or(1.0);
    let mut pressures: Vec<f64> = w_iter.collect();

    // MrWriter compatibility: separate `pressures` attribute
    if pressures.is_empty() {
        if let Some(p_attr) = get_attr(attrs, "pressures") {
            pressures = p_attr
                .split_whitespace()
                .filter_map(|t| t.parse::<f64>().ok())
                .collect();
        }
    }

    let fill = get_attr(attrs, "fill")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(-1);
    let cap_style = get_attr(attrs, "capStyle")
        .map(CapStyle::parse_xopp)
        .unwrap_or(CapStyle::Round);
    let line_style = get_attr(attrs, "style")
        .map(LineStyle::parse_xopp)
        .unwrap_or(LineStyle::Plain);
    let audio_fn = get_attr(attrs, "fn").map(|s| s.to_string());
    let audio_ts = get_attr(attrs, "ts").and_then(|v| v.parse::<u64>().ok());

    (
        Stroke {
            tool,
            color,
            width,
            points: Vec::new(),
            cap_style,
            line_style,
            fill,
            audio_fn,
            audio_ts,
        },
        pressures,
    )
}

fn start_text(attrs: &[(String, String)]) -> TextElement {
    let font = get_attr(attrs, "font").unwrap_or("Sans").to_string();
    let size = get_attr(attrs, "size")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(12.0);
    let color = get_attr(attrs, "color")
        .map(Color::parse_xopp)
        .unwrap_or(Color::BLACK);
    let wrap = get_attr(attrs, "wrap").and_then(|v| v.parse::<f64>().ok());
    let align = get_attr(attrs, "align")
        .map(TextAlign::parse_xopp)
        .unwrap_or(TextAlign::Left);
    let justify = get_attr(attrs, "justify").is_some_and(|v| v == "true" || v == "1");
    let matrix = get_attr(attrs, "matrix").and_then(parse_matrix);
    let (x, y) = if let Some(m) = matrix {
        (m[4], m[5])
    } else {
        (
            get_attr(attrs, "x")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0),
            get_attr(attrs, "y")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0),
        )
    };
    let audio_fn = get_attr(attrs, "fn").map(|s| s.to_string());
    let audio_ts = get_attr(attrs, "ts").and_then(|v| v.parse::<u64>().ok());

    TextElement {
        font,
        size,
        x,
        y,
        color,
        text: String::new(),
        wrap,
        align,
        justify,
        matrix,
        audio_fn,
        audio_ts,
    }
}

fn start_image(attrs: &[(String, String)]) -> (Rect, Option<(f64, f64)>, Option<[f64; 6]>) {
    let matrix = get_attr(attrs, "matrix").and_then(parse_matrix);
    let natural_size = get_attr(attrs, "naturalSize").and_then(|s| {
        let mut it = s.split_whitespace().filter_map(|t| t.parse::<f64>().ok());
        Some((it.next()?, it.next()?))
    });
    let rect = if let Some(m) = matrix {
        let (nw, nh) = natural_size.unwrap_or((100.0, 100.0));
        Rect {
            min_x: m[4],
            min_y: m[5],
            max_x: m[4] + m[0] * nw,
            max_y: m[5] + m[3] * nh,
        }
    } else {
        Rect {
            min_x: get_attr(attrs, "left")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0),
            min_y: get_attr(attrs, "top")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0.0),
            max_x: get_attr(attrs, "right")
                .and_then(|v| v.parse().ok())
                .unwrap_or(100.0),
            max_y: get_attr(attrs, "bottom")
                .and_then(|v| v.parse().ok())
                .unwrap_or(100.0),
        }
    };
    (rect, natural_size, matrix)
}

pub fn serialize_xml(doc: &Document) -> Result<String, XoppError> {
    let mut out = Cursor::new(Vec::new());
    let mut w = Writer::new_with_indent(&mut out, ' ', 0);

    w.write_event(Event::Decl(BytesDecl::new("1.0", None, Some("no"))))
        .map_err(|e| XoppError::Xml(e.to_string()))?;

    let mut root = BytesStart::new("xournal");
    root.push_attribute(("creator", "Rustnote 0.1.0"));
    root.push_attribute(("fileversion", "4"));
    w.write_event(Event::Start(root))
        .map_err(|e| XoppError::Xml(e.to_string()))?;

    // <title>
    let title = if doc.title.is_empty() {
        "Xournal++ document - see https://xournalpp.github.io/"
    } else {
        doc.title.as_str()
    };
    w.write_event(Event::Start(BytesStart::new("title")))
        .map_err(|e| XoppError::Xml(e.to_string()))?;
    w.write_event(Event::Text(BytesText::new(title)))
        .map_err(|e| XoppError::Xml(e.to_string()))?;
    w.write_event(Event::End(BytesEnd::new("title")))
        .map_err(|e| XoppError::Xml(e.to_string()))?;

    // <preview>
    if let Some(prev) = &doc.preview_b64 {
        w.write_event(Event::Start(BytesStart::new("preview")))
            .map_err(|e| XoppError::Xml(e.to_string()))?;
        w.write_event(Event::Text(BytesText::new(prev)))
            .map_err(|e| XoppError::Xml(e.to_string()))?;
        w.write_event(Event::End(BytesEnd::new("preview")))
            .map_err(|e| XoppError::Xml(e.to_string()))?;
    }

    let mut first_pdf = true;

    for page in &doc.pages {
        let mut p_el = BytesStart::new("page");
        let w_s = format_f64(page.width);
        let h_s = format_f64(page.height);
        p_el.push_attribute(("width", w_s.as_str()));
        p_el.push_attribute(("height", h_s.as_str()));
        w.write_event(Event::Start(p_el))
            .map_err(|e| XoppError::Xml(e.to_string()))?;

        // <background>
        let mut bg_el = BytesStart::new("background");
        if let Some(name) = &page.bg_name {
            bg_el.push_attribute(("name", name.as_str()));
        }
        match &page.background {
            Background::Solid {
                color,
                style,
                config,
            } => {
                bg_el.push_attribute(("type", "solid"));
                let c_s = color.to_xopp_hex(Some(0xff));
                bg_el.push_attribute(("color", c_s.as_str()));
                let (style_str, cfg_str) = style.xopp_style_and_config(config);
                bg_el.push_attribute(("style", style_str));
                if !cfg_str.is_empty() {
                    bg_el.push_attribute(("config", cfg_str.as_str()));
                }
            }
            Background::Pdf {
                page_no,
                domain,
                filename,
            } => {
                bg_el.push_attribute(("type", "pdf"));
                if first_pdf {
                    first_pdf = false;
                    let dom = domain.as_deref().unwrap_or(if doc.pdf_bg_attached {
                        "attach"
                    } else {
                        "absolute"
                    });
                    if let Some(f) = filename.as_deref().or(doc.pdf_bg_path.as_deref()) {
                        bg_el.push_attribute(("domain", dom));
                        bg_el.push_attribute(("filename", f));
                    }
                }
                let pn = page_no.to_string();
                bg_el.push_attribute(("pageno", pn.as_str()));
            }
            Background::Image { domain, filename } => {
                bg_el.push_attribute(("type", "pixmap"));
                bg_el.push_attribute(("domain", domain.as_str()));
                bg_el.push_attribute(("filename", filename.as_str()));
            }
        }
        w.write_event(Event::Empty(bg_el))
            .map_err(|e| XoppError::Xml(e.to_string()))?;

        let layers_slice: &[Layer] = &page.layers;
        if layers_slice.is_empty() {
            w.write_event(Event::Empty(BytesStart::new("layer")))
                .map_err(|e| XoppError::Xml(e.to_string()))?;
        }

        for layer in layers_slice {
            let mut l_el = BytesStart::new("layer");
            if let Some(name) = &layer.name {
                if !name.is_empty() {
                    l_el.push_attribute(("name", name.as_str()));
                }
            }
            w.write_event(Event::Start(l_el))
                .map_err(|e| XoppError::Xml(e.to_string()))?;

            for elem in &layer.elements {
                match elem {
                    Element::Stroke(s) => {
                        if s.points.len() < 2 {
                            continue;
                        }
                        let mut el = BytesStart::new("stroke");
                        el.push_attribute(("tool", s.tool.as_xopp()));
                        if s.tool == StrokeTool::Pen {
                            if let Some(ts) = s.audio_ts {
                                let ts_s = ts.to_string();
                                el.push_attribute(("ts", ts_s.as_str()));
                            }
                            if let Some(fn_s) = &s.audio_fn {
                                el.push_attribute(("fn", fn_s.as_str()));
                            }
                        }
                        let alpha = if s.tool == StrokeTool::Highlighter {
                            0x7f
                        } else {
                            0xff
                        };
                        let col_s = s.color.to_xopp_hex(Some(alpha));
                        el.push_attribute(("color", col_s.as_str()));

                        let width_s = if s.has_pressure() {
                            let mut parts = Vec::with_capacity(s.points.len());
                            parts.push(format_f64(s.width));
                            for p in &s.points[..s.points.len() - 1] {
                                parts.push(format_f64(p.pressure.unwrap_or(s.width)));
                            }
                            parts.join(" ")
                        } else {
                            format_f64(s.width)
                        };
                        el.push_attribute(("width", width_s.as_str()));

                        if s.fill != -1 {
                            let fs = s.fill.to_string();
                            el.push_attribute(("fill", fs.as_str()));
                        }
                        el.push_attribute(("capStyle", s.cap_style.as_xopp()));
                        if let Some(ls) = s.line_style.as_xopp() {
                            el.push_attribute(("style", ls.as_str()));
                        }

                        w.write_event(Event::Start(el))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                        let mut coords = String::with_capacity(s.points.len() * 18);
                        for (i, p) in s.points.iter().enumerate() {
                            if i > 0 {
                                coords.push(' ');
                            }
                            coords.push_str(&format_f64(p.x));
                            coords.push(' ');
                            coords.push_str(&format_f64(p.y));
                        }
                        w.write_event(Event::Text(BytesText::new(&coords)))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                        w.write_event(Event::End(BytesEnd::new("stroke")))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                    }
                    Element::Text(t) => {
                        if t.text.is_empty() {
                            continue;
                        }
                        let mut el = BytesStart::new("text");
                        el.push_attribute(("font", t.font.as_str()));
                        let sz = format_f64(t.size);
                        el.push_attribute(("size", sz.as_str()));
                        if let Some(m) = t.matrix {
                            let ms = m.iter().map(|v| format_f64(*v)).collect::<Vec<_>>().join(" ");
                            el.push_attribute(("matrix", ms.as_str()));
                        } else {
                            let xs = format_f64(t.x);
                            let ys = format_f64(t.y);
                            el.push_attribute(("x", xs.as_str()));
                            el.push_attribute(("y", ys.as_str()));
                        }
                        let col = t.color.to_xopp_hex(Some(0xff));
                        el.push_attribute(("color", col.as_str()));
                        if let Some(wv) = t.wrap {
                            let ws = format_f64(wv);
                            el.push_attribute(("wrap", ws.as_str()));
                        }
                        if t.align != TextAlign::Left {
                            el.push_attribute(("align", t.align.as_xopp()));
                        }
                        if t.justify {
                            el.push_attribute(("justify", "true"));
                        }
                        if let Some(ts) = t.audio_ts {
                            let ts_s = ts.to_string();
                            el.push_attribute(("ts", ts_s.as_str()));
                        }
                        if let Some(fn_s) = &t.audio_fn {
                            el.push_attribute(("fn", fn_s.as_str()));
                        }
                        w.write_event(Event::Start(el))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                        w.write_event(Event::Text(BytesText::new(&t.text)))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                        w.write_event(Event::End(BytesEnd::new("text")))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                    }
                    Element::Image(img) => {
                        let mut el = BytesStart::new("image");
                        if let Some(m) = img.matrix {
                            let ms = m.iter().map(|v| format_f64(*v)).collect::<Vec<_>>().join(" ");
                            el.push_attribute(("matrix", ms.as_str()));
                        } else {
                            let l_s = format_f64(img.rect.min_x);
                            let t_s = format_f64(img.rect.min_y);
                            let r_s = format_f64(img.rect.max_x);
                            let b_s = format_f64(img.rect.max_y);
                            el.push_attribute(("left", l_s.as_str()));
                            el.push_attribute(("top", t_s.as_str()));
                            el.push_attribute(("right", r_s.as_str()));
                            el.push_attribute(("bottom", b_s.as_str()));
                            if let Some((nw, nh)) = img.natural_size {
                                let ns = format!("{} {}", format_f64(nw), format_f64(nh));
                                el.push_attribute(("naturalSize", ns.as_str()));
                            }
                        }
                        w.write_event(Event::Start(el))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                        let b64 = BASE64.encode(&img.data);
                        w.write_event(Event::Text(BytesText::new(&b64)))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                        w.write_event(Event::End(BytesEnd::new("image")))
                            .map_err(|e| XoppError::Xml(e.to_string()))?;
                    }
                    Element::Raw(raw) => {
                        // Write preserved raw XML directly
                        w.get_mut()
                            .write_all(raw.raw_xml.as_bytes())
                            .map_err(|e| XoppError::Io(e.to_string()))?;
                    }
                }
            }

            w.write_event(Event::End(BytesEnd::new("layer")))
                .map_err(|e| XoppError::Xml(e.to_string()))?;
        }

        w.write_event(Event::End(BytesEnd::new("page")))
            .map_err(|e| XoppError::Xml(e.to_string()))?;
    }

    w.write_event(Event::End(BytesEnd::new("xournal")))
        .map_err(|e| XoppError::Xml(e.to_string()))?;

    let bytes = out.into_inner();
    String::from_utf8(bytes).map_err(|e| XoppError::Xml(e.to_string()))
}
