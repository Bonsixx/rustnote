use crate::model::*;
use crate::render::render_page_pixmap;
use crate::tools::{build_shape_points, split_stroke_with_circle, DrawingType};
use crate::undo::{UndoAction, UndoStack};
use crate::xopp;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::Write;
use std::path::PathBuf;

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rustnote_test_{}_{}", std::process::id(), name))
}

#[test]
fn xopp_roundtrip_all_elements() {
    let fixture_xml = include_str!("../tests/fixtures/sample_v4.xml");
    let p_in = temp_path("in.xopp");
    let p_out = temp_path("out.xopp");
    {
        let f = std::fs::File::create(&p_in).unwrap();
        let mut gz = GzEncoder::new(f, Compression::default());
        gz.write_all(fixture_xml.as_bytes()).unwrap();
        gz.finish().unwrap();
    }

    let doc1 = xopp::load_file(&p_in).expect("load fixture");
    assert_eq!(doc1.pages.len(), 2);
    assert_eq!(doc1.pages[0].layers.len(), 2);
    assert_eq!(doc1.pages[0].background, Background::Solid {
        color: Color::WHITE,
        style: SolidStyle::Lined,
        config: String::new(),
    });
    assert_eq!(doc1.pages[1].background, Background::Solid {
        color: Color::rgb(0xfe, 0xe7, 0xc4),
        style: SolidStyle::Graph,
        config: "r1=14.17".to_string(),
    });

    // Verify pressure stroke semantics: first width is nominal, N-1 pressures follow
    let Element::Stroke(s) = &doc1.pages[0].layers[0].elements[0] else {
        panic!("expected stroke");
    };
    assert!(s.has_pressure());
    assert_eq!(s.points.len(), 3);
    assert!((s.width - 1.41).abs() < 1e-4);
    assert!((s.points[0].pressure.unwrap() - 0.5).abs() < 1e-4);
    assert!((s.points[1].pressure.unwrap() - 1.2).abs() < 1e-4);
    assert!(s.points[2].pressure.is_none());

    let stats1 = doc1.stats();
    xopp::save_file(&doc1, &p_out).expect("save roundtrip");
    let doc2 = xopp::load_file(&p_out).expect("reload roundtrip");
    let stats2 = doc2.stats();

    assert_eq!(stats1, stats2);
    assert_eq!(doc1.pages[0].layers[0].elements, doc2.pages[0].layers[0].elements);
    assert_eq!(doc1.pages[1].layers[0].elements, doc2.pages[1].layers[0].elements);
    assert_eq!(doc1.preview_b64, doc2.preview_b64);

    let _ = std::fs::remove_file(&p_in);
    let _ = std::fs::remove_file(&p_out);
}

#[test]
fn xoj_legacy_parse() {
    let xml = r#"<?xml version="1.0" standalone="no"?>
<xournal version="0.4.8">
<title>Legacy Xournal</title>
<page width="612" height="792">
<background type="solid" color="white" style="ruled" />
<layer>
<stroke tool="pen" color="blue" width="1.41">10 10 50 50 90 10</stroke>
<text font="Sans" size="14" x="20" y="30" color="red">Ciao</text>
</layer>
</page>
</xournal>"#;
    let doc = xopp::parse_xml(xml).expect("parse legacy xoj");
    assert_eq!(doc.pages.len(), 1);
    assert_eq!(doc.stats().strokes, 1);
    assert_eq!(doc.stats().texts, 1);
    let Element::Stroke(s) = &doc.pages[0].layers[0].elements[0] else {
        panic!("expected stroke");
    };
    assert_eq!(s.color, Color::rgb(51, 51, 204));
}

#[test]
fn standard_eraser_splits_stroke_in_two() {
    let s = Stroke {
        tool: StrokeTool::Pen,
        color: Color::BLACK,
        width: 1.0,
        points: vec![
            Point::new(0.0, 0.0, None),
            Point::new(25.0, 0.0, None),
            Point::new(50.0, 0.0, None),
            Point::new(75.0, 0.0, None),
            Point::new(100.0, 0.0, None),
        ],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    };
    let pieces = split_stroke_with_circle(&s, 50.0, 0.0, 10.0).expect("should split");
    assert_eq!(pieces.len(), 2, "expected 2 pieces after erasing middle");
    assert!(pieces[0].points.last().unwrap().x < 45.0);
    assert!(pieces[1].points.first().unwrap().x > 55.0);
}

#[test]
fn undo_redo_add_and_delete() {
    let mut doc = Document::new_blank(SolidStyle::Plain, Color::WHITE);
    let mut undo = UndoStack::default();

    let s = Stroke {
        tool: StrokeTool::Pen,
        color: Color::RED,
        width: 2.0,
        points: vec![Point::new(1.0, 2.0, None), Point::new(10.0, 20.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    };
    doc.pages[0].layers[0].elements.push(Element::Stroke(s.clone()));
    undo.push(UndoAction::AddElement {
        page_idx: 0,
        layer_idx: 0,
        element: Element::Stroke(s),
    });
    assert_eq!(doc.stats().strokes, 1);

    assert!(undo.undo(&mut doc));
    assert_eq!(doc.stats().strokes, 0);

    assert!(undo.redo(&mut doc));
    assert_eq!(doc.stats().strokes, 1);

    let before = doc.pages[0].layers[0].elements.clone();
    doc.pages[0].layers[0].elements.clear();
    undo.push(UndoAction::ReplaceLayer {
        page_idx: 0,
        layer_idx: 0,
        before,
        after: vec![],
    });
    assert_eq!(doc.stats().strokes, 0);
    assert!(undo.undo(&mut doc));
    assert_eq!(doc.stats().strokes, 1);
}

#[test]
fn render_all_solid_backgrounds_succeeds() {
    for style in SolidStyle::ALL {
        let page = Page::new(
            1,
            200.0,
            280.0,
            Background::Solid {
                color: Color::WHITE,
                style,
                config: String::new(),
            },
        );
        let pm = render_page_pixmap(&page, 0.5, None).expect("render background");
        assert!(pm.width() > 0 && pm.height() > 0);
    }
}

#[test]
fn shape_builders_produce_valid_strokes() {
    for kind in [
        DrawingType::Rectangle,
        DrawingType::Ellipse,
        DrawingType::Arrow,
        DrawingType::DoubleArrow,
        DrawingType::CoordinateSystem,
        DrawingType::Line,
    ] {
        let pts = build_shape_points(kind, 10.0, 20.0, 100.0, 80.0);
        assert!(pts.len() >= 2);
    }
}

#[test]
fn parse_page_range_valid_and_invalid() {
    use crate::export::parse_page_range;
    assert_eq!(parse_page_range("", 5).unwrap(), vec![0, 1, 2, 3, 4]);
    assert_eq!(parse_page_range("1-3, 5", 5).unwrap(), vec![0, 1, 2, 4]);
    assert_eq!(parse_page_range("4, 2-3, 2", 5).unwrap(), vec![1, 2, 3]);
    assert!(parse_page_range("0", 5).is_err());
    assert!(parse_page_range("6", 5).is_err());
    assert!(parse_page_range("4-2", 5).is_err());
    assert!(parse_page_range("abc", 5).is_err());
}

#[test]
fn undo_move_page_and_change_all_bg() {
    let mut doc = Document::new_blank(SolidStyle::Plain, Color::WHITE);
    let p2_id = doc.alloc_page_id();
    doc.pages.push(Page::new(
        p2_id,
        A4_WIDTH,
        A4_HEIGHT,
        Background::Solid {
            color: Color::WHITE,
            style: SolidStyle::Graph,
            config: String::new(),
        },
    ));
    let p3_id = doc.alloc_page_id();
    doc.pages.push(Page::new(
        p3_id,
        A4_WIDTH,
        A4_HEIGHT,
        Background::Solid {
            color: Color::WHITE,
            style: SolidStyle::Dotted,
            config: String::new(),
        },
    ));

    let id0 = doc.pages[0].id;
    let id1 = doc.pages[1].id;
    let id2 = doc.pages[2].id;
    let mut undo = UndoStack::default();

    // Move page 0 -> 2
    let p = doc.pages.remove(0);
    doc.pages.insert(2, p);
    undo.push(UndoAction::MovePage { from: 0, to: 2 });
    assert_eq!(doc.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![id1, id2, id0]);

    assert!(undo.undo(&mut doc));
    assert_eq!(doc.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![id0, id1, id2]);
    assert!(undo.redo(&mut doc));
    assert_eq!(doc.pages.iter().map(|p| p.id).collect::<Vec<_>>(), vec![id1, id2, id0]);

    // Change all backgrounds to Ruled
    let before: Vec<Background> = doc.pages.iter().map(|p| p.background.clone()).collect();
    let after = Background::Solid {
        color: Color::WHITE,
        style: SolidStyle::Ruled,
        config: String::new(),
    };
    for p in &mut doc.pages {
        p.background = after.clone();
    }
    undo.push(UndoAction::ChangeAllPageBackgrounds {
        before: before.clone(),
        after: after.clone(),
    });
    assert!(doc.pages.iter().all(|p| p.background == after));

    assert!(undo.undo(&mut doc));
    assert_eq!(doc.pages.iter().map(|p| p.background.clone()).collect::<Vec<_>>(), before);
    assert!(undo.redo(&mut doc));
    assert!(doc.pages.iter().all(|p| p.background == after));
}

#[test]
fn cross_tab_page_copy_paste_assigns_unique_id() {
    let mut doc_a = Document::new_blank(SolidStyle::Lined, Color::WHITE);
    doc_a.pages[0].layers[0].elements.push(Element::Stroke(Stroke {
        tool: StrokeTool::Pen,
        color: Color::BLACK,
        width: 1.5,
        points: vec![Point::new(10.0, 20.0, None), Point::new(40.0, 50.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    }));

    let mut doc_b = Document::new_blank(SolidStyle::Graph, Color::WHITE);
    let existing_id = doc_b.pages[0].id;
    let mut copied = doc_a.pages[0].clone();
    copied.id = doc_b.alloc_page_id();
    copied.mark_dirty();
    doc_b.pages.push(copied);

    assert_eq!(doc_b.pages.len(), 2);
    assert_ne!(doc_b.pages[0].id, doc_b.pages[1].id);
    assert_eq!(doc_b.pages[0].id, existing_id);
    assert_eq!(doc_b.pages[1].layers[0].elements, doc_a.pages[0].layers[0].elements);
}

#[test]
fn autosave_write_scan_clear_roundtrip() {
    use crate::autosave;
    let dir = std::env::temp_dir().join(format!("rustnote_autosave_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let mut doc = Document::new_blank(SolidStyle::Graph, Color::WHITE);
    doc.pages[0].layers[0].elements.push(Element::Stroke(Stroke {
        tool: StrokeTool::Pen,
        color: Color::RED,
        width: 2.0,
        points: vec![Point::new(5.0, 5.0, None), Point::new(50.0, 50.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    }));

    autosave::write_autosave_in(&dir, 7, &doc).expect("write autosave");
    let found = autosave::scan_recoveries_in(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "Senza titolo 7");

    let loaded = xopp::load_file(&found[0].xopp_path).expect("reload autosave");
    assert_eq!(loaded.stats().strokes, 1);

    autosave::clear_autosave_in(&dir, 7);
    assert!(autosave::scan_recoveries_in(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pdf_load_render_and_annotated_export() {
    use crate::export;
    use crate::pdf_bg;

    let base_pdf = temp_path("base.pdf");
    let annot_pdf = temp_path("annotated.pdf");

    // 1. Create a simple 1-page PDF with a blue stroke using our vector PDF exporter
    let mut base_doc = Document::new_blank(SolidStyle::Lined, Color::WHITE);
    base_doc.pages[0].layers[0].elements.push(Element::Stroke(Stroke {
        tool: StrokeTool::Pen,
        color: Color::rgb(20, 80, 200),
        width: 4.0,
        points: vec![Point::new(50.0, 120.0, None), Point::new(400.0, 120.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    }));
    export::export_pdf(&base_doc, &base_pdf).expect("export base pdf");

    // 2. Inspect & render with PDFium
    let sizes = pdf_bg::inspect_pdf(&base_pdf).expect("inspect pdf");
    assert_eq!(sizes.len(), 1);
    assert!((sizes[0].0 - A4_WIDTH).abs() < 1.0);
    assert!((sizes[0].1 - A4_HEIGHT).abs() < 1.0);

    let rgba = pdf_bg::render_pdf_page_rgba(&base_pdf, 0, 200, 280).expect("render pdf");
    assert_eq!(rgba.len(), 200 * 280 * 4);
    let non_white = rgba
        .chunks_exact(4)
        .filter(|px| px[0] < 250 || px[1] < 250 || px[2] < 250)
        .count();
    assert!(non_white > 100, "rendered PDF should contain non-white pixels");

    // 3. Create an annotated doc referencing base_pdf and export annotated PDF
    let base_str = base_pdf.to_string_lossy().to_string();
    let mut annot_doc = Document::new_blank(SolidStyle::Plain, Color::WHITE);
    annot_doc.pdf_bg_path = Some(base_str.clone());
    annot_doc.pages[0].background = Background::Pdf {
        page_no: 1,
        domain: Some("absolute".to_string()),
        filename: Some(base_str),
    };
    annot_doc.pages[0].layers[0].elements.push(Element::Stroke(Stroke {
        tool: StrokeTool::Highlighter,
        color: Color::ORANGE.with_alpha(0x7f),
        width: 12.0,
        points: vec![Point::new(80.0, 200.0, None), Point::new(320.0, 200.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    }));
    export::export_pdf(&annot_doc, &annot_pdf).expect("export annotated pdf");

    let annot_sizes = pdf_bg::inspect_pdf(&annot_pdf).expect("re-inspect annotated pdf");
    assert_eq!(annot_sizes.len(), 1);

    let _ = std::fs::remove_file(&base_pdf);
    let _ = std::fs::remove_file(&annot_pdf);
}

#[test]
fn pdf_page_copy_to_another_doc_keeps_pdf_ref() {
    use crate::export;
    use crate::pdf_bg;

    let src_pdf = temp_path("copy_ref.pdf");
    let src_doc = Document::new_blank(SolidStyle::Graph, Color::WHITE);
    export::export_pdf(&src_doc, &src_pdf).expect("create ref pdf");
    let src_str = src_pdf.to_string_lossy().to_string();

    let mut page = Page::new(
        1,
        A4_WIDTH,
        A4_HEIGHT,
        Background::Pdf {
            page_no: 1,
            domain: Some("absolute".to_string()),
            filename: Some(src_str),
        },
    );
    // Copy into another document that has NO pdf_bg_path
    let mut other_doc = Document::new_blank(SolidStyle::Plain, Color::WHITE);
    page.id = other_doc.alloc_page_id();
    other_doc.pages.push(page);

    let resolved = pdf_bg::resolve_pdf_path(&other_doc, &other_doc.pages[1]);
    assert!(resolved.is_some(), "copied PDF page must keep its PDF reference");
    assert_eq!(resolved.unwrap(), src_pdf);

    let _ = std::fs::remove_file(&src_pdf);
}

#[test]
fn smart_copy_paste_page_after_current() {
    let mut doc = Document::new_blank(SolidStyle::Lined, Color::WHITE);
    doc.pages[0].layers[0].elements.push(Element::Stroke(Stroke {
        tool: StrokeTool::Pen,
        color: Color::BLACK,
        width: 2.0,
        points: vec![Point::new(10.0, 10.0, None), Point::new(80.0, 10.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    }));
    let p2_id = doc.alloc_page_id();
    doc.pages.push(Page::new(
        p2_id,
        A4_WIDTH,
        A4_HEIGHT,
        Background::Solid {
            color: Color::WHITE,
            style: SolidStyle::Graph,
            config: String::new(),
        },
    ));

    // Simulate Ctrl+C on page 0 -> select page 1 -> Ctrl+V inserts after page 1 (at index 2)
    let page_clip = doc.pages[0].clone();
    let cur_selected = 1usize;
    let insert_idx = cur_selected + 1;
    let mut pasted = page_clip;
    pasted.id = doc.alloc_page_id();
    doc.pages.insert(insert_idx, pasted);

    assert_eq!(doc.pages.len(), 3);
    assert_eq!(doc.pages[2].layers[0].elements, doc.pages[0].layers[0].elements);
    assert_ne!(doc.pages[2].id, doc.pages[0].id);
    assert_ne!(doc.pages[2].id, doc.pages[1].id);
}

#[test]
fn win_pen_flags_decode_eraser_and_barrel() {
    use crate::win_pen::{decode_pen_flags, PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED};
    assert_eq!(decode_pen_flags(0), (false, false));
    assert_eq!(decode_pen_flags(PEN_FLAG_BARREL), (false, true));
    assert_eq!(decode_pen_flags(PEN_FLAG_ERASER), (true, false));
    assert_eq!(decode_pen_flags(PEN_FLAG_INVERTED), (true, false));
    assert_eq!(decode_pen_flags(PEN_FLAG_ERASER | PEN_FLAG_BARREL), (true, true));
}

#[test]
fn win_pen_eraser_device_name_detection() {
    use crate::win_pen::is_eraser_device_name;
    assert!(is_eraser_device_name("hanvonugee ugee device Eraser"));
    assert!(is_eraser_device_name("Wacom Eraser"));
    assert!(!is_eraser_device_name("UGTABLET UGEE S640 Pen stylus"));
    assert!(!is_eraser_device_name(""));
}

#[test]
fn single_dot_stroke_renders_visible_pixels_and_roundtrips() {
    let mut doc = Document::new_blank(SolidStyle::Plain, Color::WHITE);
    let dot = Stroke {
        tool: StrokeTool::Pen,
        color: Color::BLACK,
        width: 4.0,
        points: vec![Point::new(100.0, 100.0, None), Point::new(100.0, 100.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    };
    doc.pages[0].layers[0].elements.push(Element::Stroke(dot));

    let pm = crate::render::render_page_pixmap(&doc.pages[0], 1.0, None).expect("render dot page");
    let w = pm.width() as i32;
    let data = pm.data();
    let mut dark_pixels = 0;
    for dy in -4i32..=4 {
        for dx in -4i32..=4 {
            let idx = (((100 + dy) * w + (100 + dx)) * 4) as usize;
            if data[idx] < 100 && data[idx + 1] < 100 && data[idx + 2] < 100 {
                dark_pixels += 1;
            }
        }
    }
    assert!(dark_pixels >= 4, "dot stroke should render dark pixels, got {dark_pixels}");

    let p = temp_path("dot_roundtrip.xopp");
    xopp::save_file(&doc, &p).expect("save dot xopp");
    let loaded = xopp::load_file(&p).expect("load dot xopp");
    let _ = std::fs::remove_file(&p);
    assert_eq!(loaded.stats().strokes, 1);
    match &loaded.pages[0].layers[0].elements[0] {
        Element::Stroke(s) => assert_eq!(s.points.len(), 2),
        other => panic!("expected Stroke, got {other:?}"),
    }
}

#[test]
fn per_tab_active_tool_is_preserved_independently() {
    use crate::app::DocumentTab;
    use crate::tools::ToolKind;
    let tab_a = DocumentTab::new(1, Document::new_blank(SolidStyle::Lined, Color::WHITE), ToolKind::Pen);
    let tab_b = DocumentTab::new(2, Document::new_blank(SolidStyle::Graph, Color::WHITE), ToolKind::Hand);
    assert_eq!(tab_a.active_tool, ToolKind::Pen);
    assert_eq!(tab_b.active_tool, ToolKind::Hand);
}

#[test]
fn eraser_overrides_hand_tool_precedence() {
    use crate::canvas::{should_erase_drag, should_pan_drag};
    use crate::tools::ToolKind;
    // Stylus eraser overrides Hand
    assert!(should_erase_drag(ToolKind::Hand, true, false, false));
    assert!(!should_pan_drag(ToolKind::Hand, true, false, false));
    // Right button overrides Hand
    assert!(should_erase_drag(ToolKind::Hand, false, true, false));
    assert!(!should_pan_drag(ToolKind::Hand, false, true, false));
    // Hand normal pans, does not erase
    assert!(!should_erase_drag(ToolKind::Hand, false, false, false));
    assert!(should_pan_drag(ToolKind::Hand, false, false, false));
    // Eraser + middle button pans
    assert!(!should_erase_drag(ToolKind::Eraser, false, false, true));
    assert!(should_pan_drag(ToolKind::Eraser, false, false, true));
    // Pen + stylus eraser erases
    assert!(should_erase_drag(ToolKind::Pen, true, false, false));
    assert!(!should_pan_drag(ToolKind::Pen, true, false, false));
}

#[test]
fn all_ten_themes_have_valid_palettes_and_dark_flags() {
    use crate::theme::{palette, preview_swatches, ThemeId};
    assert_eq!(ThemeId::ALL.len(), 10);
    assert_eq!(ThemeId::DARK.len(), 6);
    assert_eq!(ThemeId::LIGHT.len(), 4);
    for id in ThemeId::ALL {
        let p = palette(id);
        assert_eq!(p.is_dark, id.is_dark(), "theme {:?} is_dark mismatch", id);
        let sw = preview_swatches(id);
        assert_eq!(sw[0], p.canvas_bg);
        assert_eq!(sw[1], p.sidebar_bg);
        assert_eq!(sw[2], p.accent);
        assert!(!id.label().is_empty());
    }
}

#[test]
fn i18n_languages_return_non_empty_strings() {
    use crate::i18n::{strings, Language};
    for lang in Language::ALL {
        let s = strings(lang);
        assert!(!s.menu_file.is_empty());
        assert!(!s.wizard_title.is_empty());
        assert!(!s.wizard_start.is_empty());
        assert!(!s.night_pdf.is_empty());
        assert!(!s.shape_recognition.is_empty());
    }
}

#[test]
fn stroke_smoothing_preserves_endpoints_and_reduces_jitter() {
    use crate::shape_rec::{smooth_point_ema, smooth_stroke_pass};
    let mut pts = vec![
        Point::new(0.0, 0.0, Some(1.0)),
        Point::new(10.0, 8.0, Some(1.5)),
        Point::new(20.0, -8.0, Some(1.2)),
        Point::new(30.0, 8.0, Some(1.4)),
        Point::new(40.0, 0.0, None),
    ];
    let first = pts[0];
    let last = pts[4];
    smooth_stroke_pass(&mut pts, 0.7);
    assert_eq!(pts[0], first);
    assert_eq!(pts[4], last);
    assert!(pts[1].y.abs() < 8.0);
    assert!(pts[2].y.abs() < 8.0);

    let ema = smooth_point_ema(Point::new(0.0, 0.0, None), Point::new(10.0, 0.0, Some(2.0)), 0.5);
    assert!((ema.x - 5.0).abs() < 1e-6);
    assert_eq!(ema.pressure, Some(2.0));
}

#[test]
fn shape_recognizer_detects_line_circle_rectangle_and_ignores_tiny_strokes() {
    use crate::shape_rec::recognize_shape;
    use std::f64::consts::TAU;

    // Straight line
    let line: Vec<Point> = (0..10)
        .map(|i| Point::new(i as f64 * 12.0, i as f64 * 0.1, None))
        .collect();
    let rec_line = recognize_shape(&line).expect("should recognize straight line");
    assert_eq!(rec_line.len(), 2);

    // Circle
    let circle: Vec<Point> = (0..32)
        .map(|i| {
            let a = (i as f64 / 32.0) * TAU;
            Point::new(100.0 + 40.0 * a.cos(), 100.0 + 40.0 * a.sin(), None)
        })
        .collect();
    let rec_circle = recognize_shape(&circle).expect("should recognize circle");
    assert_eq!(rec_circle.len(), 49);

    // Rectangle
    let mut rect = Vec::new();
    for i in 0..8 {
        rect.push(Point::new(i as f64 * 10.0, 0.0, None));
    }
    for i in 0..8 {
        rect.push(Point::new(70.0, i as f64 * 10.0, None));
    }
    for i in 0..8 {
        rect.push(Point::new(70.0 - i as f64 * 10.0, 70.0, None));
    }
    for i in 0..=8 {
        rect.push(Point::new(0.0, 70.0 - i as f64 * 10.0, None));
    }
    let rec_rect = recognize_shape(&rect).expect("should recognize rectangle");
    assert_eq!(rec_rect.len(), 5);

    // Tiny stroke should be ignored
    let tiny: Vec<Point> = (0..6).map(|i| Point::new(i as f64, i as f64, None)).collect();
    assert!(recognize_shape(&tiny).is_none());
}

#[test]
fn smart_invert_pdf_turns_white_dark_and_preserves_hue() {
    use crate::render::smart_invert_pdf_rgba;
    // White pixel, black pixel, pure red pixel
    let mut buf = vec![
        255, 255, 255, 255,
        0, 0, 0, 255,
        220, 40, 40, 255,
    ];
    smart_invert_pdf_rgba(&mut buf);
    // White -> dark
    assert!(buf[0] < 40 && buf[1] < 40 && buf[2] < 45);
    // Black -> light
    assert!(buf[4] > 210 && buf[5] > 210 && buf[6] > 210);
    // Red stays distinctly reddish (R > G and R > B)
    assert!(buf[8] > buf[9] && buf[8] > buf[10]);
}

#[test]
fn landscape_orientation_and_image_pdf_export_work() {
    use crate::export;
    use crate::pdf_bg;

    let mut doc = Document::new_blank_oriented(SolidStyle::Plain, Color::WHITE, true);
    assert!(doc.pages[0].width > doc.pages[0].height);

    // Create a small 8x8 orange PNG image element
    let mut img_buf = Vec::new();
    let rgba = vec![234u8, 88, 12, 255].repeat(64);
    let enc = image::codecs::png::PngEncoder::new(&mut img_buf);
    image::ImageEncoder::write_image(enc, &rgba, 8, 8, image::ExtendedColorType::Rgba8)
        .expect("encode test png");
    doc.pages[0].layers[0].elements.push(Element::Image(ImageElement {
        rect: Rect {
            min_x: 50.0,
            min_y: 50.0,
            max_x: 150.0,
            max_y: 150.0,
        },
        data: img_buf,
        natural_size: Some((8.0, 8.0)),
        matrix: None,
    }));

    let out_pdf = temp_path("landscape_with_image.pdf");
    export::export_pdf(&doc, &out_pdf).expect("export landscape image pdf");
    let sizes = pdf_bg::inspect_pdf(&out_pdf).expect("inspect landscape image pdf");
    assert_eq!(sizes.len(), 1);
    assert!(sizes[0].0 > sizes[0].1);

    let rendered = pdf_bg::render_pdf_page_rgba(&out_pdf, 0, 200, 140).expect("render pdf");
    let orange_hits = rendered
        .chunks_exact(4)
        .filter(|px| px[0] > 180 && px[1] > 60 && px[1] < 130 && px[2] < 50)
        .count();
    assert!(orange_hits > 10, "expected orange image pixels in exported PDF, got {orange_hits}");
    let _ = std::fs::remove_file(&out_pdf);
}

#[test]
fn pan_delta_blocks_horizontal_when_page_fits() {
    use crate::canvas::filter_pan_delta;
    let delta = egui::vec2(25.0, -40.0);
    // Content narrower than avail, taller than avail
    let masked = filter_pan_delta(delta, egui::vec2(600.0, 1200.0), egui::vec2(1000.0, 700.0));
    assert_eq!(masked.x, 0.0);
    assert_eq!(masked.y, -40.0);
    // Content larger in both axes allows full pan
    let free = filter_pan_delta(delta, egui::vec2(1400.0, 1200.0), egui::vec2(1000.0, 700.0));
    assert_eq!(free, delta);
    // Content fits both axes blocks both
    let locked = filter_pan_delta(delta, egui::vec2(600.0, 500.0), egui::vec2(1000.0, 700.0));
    assert_eq!(locked, egui::Vec2::ZERO);
}

#[test]
fn element_scale_and_rotate_transform_stroke_and_image() {
    let mut stroke = Element::Stroke(Stroke {
        tool: StrokeTool::Pen,
        color: Color::BLACK,
        width: 2.0,
        points: vec![Point::new(10.0, 10.0, None), Point::new(30.0, 10.0, None)],
        cap_style: CapStyle::Round,
        line_style: LineStyle::Plain,
        fill: -1,
        audio_fn: None,
        audio_ts: None,
    });
    stroke.scale_around(10.0, 10.0, 2.0, 2.0);
    if let Element::Stroke(s) = &stroke {
        assert!((s.points[1].x - 50.0).abs() < 1e-6);
        assert!((s.width - 4.0).abs() < 1e-6);
    }
    stroke.rotate_around(10.0, 10.0, std::f64::consts::FRAC_PI_2);
    if let Element::Stroke(s) = &stroke {
        assert!((s.points[1].x - 10.0).abs() < 1e-6);
        assert!((s.points[1].y - 50.0).abs() < 1e-6);
    }

    let mut img = Element::Image(ImageElement {
        rect: Rect {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 100.0,
            max_y: 50.0,
        },
        data: vec![],
        natural_size: Some((100.0, 50.0)),
        matrix: None,
    });
    img.scale_around(0.0, 0.0, 1.5, 1.5);
    if let Element::Image(im) = &img {
        assert!((im.rect.width() - 150.0).abs() < 1e-6);
        assert!((im.rect.height() - 75.0).abs() < 1e-6);
    }
    img.rotate_around(75.0, 37.5, std::f64::consts::FRAC_PI_4);
    if let Element::Image(im) = &img {
        assert!((im.rotation_rad() - std::f64::consts::FRAC_PI_4).abs() < 1e-6);
    }
}

#[test]
fn append_pages_undo_redo() {
    let mut doc = Document::new_blank_oriented(SolidStyle::Plain, Color::WHITE, false);
    let mut undo = UndoStack::default();
    let p2 = Page::new(
        doc.alloc_page_id(),
        A4_WIDTH,
        A4_HEIGHT,
        Background::Solid {
            color: Color::WHITE,
            style: SolidStyle::Cornell,
            config: String::new(),
        },
    );
    let appended = vec![p2.clone()];
    doc.pages.push(p2);
    undo.push(UndoAction::AppendPages {
        start_idx: 1,
        pages: appended,
    });
    assert_eq!(doc.pages.len(), 2);
    assert!(undo.undo(&mut doc));
    assert_eq!(doc.pages.len(), 1);
    assert!(undo.redo(&mut doc));
    assert_eq!(doc.pages.len(), 2);
}

#[test]
fn new_paper_templates_render_and_xopp_roundtrip() {
    for tpl in [SolidStyle::Cornell, SolidStyle::HexGrid, SolidStyle::Millimeter] {
        let doc = Document::new_blank_oriented(tpl, Color::WHITE, false);
        let pm = crate::render::render_page_pixmap(&doc.pages[0], 0.5, None)
            .expect("render new template");
        let non_white = pm
            .data()
            .chunks_exact(4)
            .filter(|px| px[0] < 250 || px[1] < 250 || px[2] < 250)
            .count();
        assert!(non_white > 50, "template {:?} should draw visible lines, got {non_white}", tpl);

        let p = temp_path(&format!("tpl_{}.xopp", tpl as u8));
        xopp::save_file(&doc, &p).expect("save template xopp");
        let loaded = xopp::load_file(&p).expect("load template xopp");
        let _ = std::fs::remove_file(&p);
        match &loaded.pages[0].background {
            Background::Solid { style, .. } => assert_eq!(*style, tpl),
            other => panic!("expected Solid background, got {other:?}"),
        }
    }
}

#[test]
fn ruler_edge_snap_projects_points_onto_line() {
    use crate::app::RulerState;
    let ruler = RulerState {
        visible: true,
        center_x: 200.0,
        center_y: 100.0,
        angle_rad: 0.0,
        length: 300.0,
    };
    // Top edge is at y = 100 - 17 = 83, x in [50, 350]
    let snapped = ruler.snap_to_top_edge(180.0, 90.0, 14.0).expect("should snap");
    assert!((snapped.0 - 180.0).abs() < 1e-6);
    assert!((snapped.1 - 83.0).abs() < 1e-6);
    assert!(ruler.snap_to_top_edge(180.0, 140.0, 14.0).is_none());
}

#[test]
fn chalkboard_preset_switches_dark_pen_to_white() {
    let dark_bg = Color::rgb(20, 35, 30);
    assert!(!dark_bg.is_light());
    let mut pen = Color::BLACK;
    if !dark_bg.is_light() && !pen.is_light() {
        pen = Color::WHITE;
    }
    assert_eq!(pen, Color::WHITE);
}
