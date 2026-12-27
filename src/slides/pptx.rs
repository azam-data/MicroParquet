//! Writes a deck as a PowerPoint file. A chart is a real chart with its numbers behind it, a table a real table, a card shapes and
//! text, all where `scene` puts them on the screen. A chart form PowerPoint has no chart for (a treemap, a gauge) goes in as shapes.

use super::content::{self, KpiText, SlideData, TablePlan};
use super::scene::{self, Ctx};
use super::{spec, Cover, Slide, SlideItem, What};
use crate::charts::layout::{ChartLayout, Face, Measure, Prim};
use crate::pptx::{chart_body, chart_frame, chart_xml, esc, extended_body, hex6, rels, theme_xml_with, workbook, Body, ChartPart, ChartRoom, MAX_PACKAGE_BYTES, NS_A, NS_P, NS_R, XML};
use anyhow::{bail, Context, Result};
use egui::{pos2, vec2, Color32, Pos2, Rect};
use std::io::{Cursor, Write};

/// The size of a chart's text on a slide, and in a space narrower than `NARROW`.
const CHART_PT: f32 = 11.0;
const CHART_PT_NARROW: f32 = 10.0;
const NARROW: f32 = 320.0;
/// What a chart's frame keeps for its value axis and for its category names.
const AXIS_W: f32 = 60.0;
const AXIS_H: f32 = 50.0;

fn emu(v: f32) -> i64 {
    (v as f64 * 12_700.0).round() as i64
}

fn emus(r: Rect) -> (i64, i64, i64, i64) {
    (emu(r.left()), emu(r.top()), emu(r.width()).max(0), emu(r.height()).max(0))
}

/// A run of text: words, bold, colour.
type Run = (String, bool, u32);

struct Para {
    runs: Vec<Run>,
    pt: f32,
    align: &'static str,
    /// The height of a line, in points.
    line_h: f32,
    after: f32,
    bullet: Option<u32>,
}

impl Para {
    fn one(text: &str, pt: f32, bold: bool, colour: u32, line_h: f32) -> Para {
        Para { runs: vec![(text.to_string(), bold, colour)], pt, align: "l", line_h, after: 0.0, bullet: None }
    }

    fn xml(&self) -> String {
        let hundred = |v: f32| (v * 100.0).round() as i64;
        let (indent, bullet) = match self.bullet {
            Some(c) => (format!(" marL=\"{0}\" indent=\"-{0}\"", emu(scene::BULLET_INDENT)), format!("<a:buClr><a:srgbClr val=\"{}\"/></a:buClr><a:buFont typeface=\"Arial\"/><a:buChar char=\"\u{2022}\"/>", hex6(c))),
            None => (String::new(), "<a:buNone/>".to_string()),
        };
        let size = hundred(self.pt);
        let runs: String = self.runs.iter().filter(|r| !r.0.is_empty()).map(|(t, b, c)| format!("<a:r><a:rPr lang=\"en-US\" sz=\"{size}\" b=\"{}\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r>", u8::from(*b), hex6(*c), esc(t))).collect();
        format!("<a:p><a:pPr algn=\"{}\"{indent}><a:lnSpc><a:spcPts val=\"{}\"/></a:lnSpc><a:spcBef><a:spcPts val=\"0\"/></a:spcBef><a:spcAft><a:spcPts val=\"{}\"/></a:spcAft>{bullet}</a:pPr>{runs}<a:endParaRPr lang=\"en-US\" sz=\"{size}\"/></a:p>", self.align, hundred(self.line_h), hundred(self.after))
    }
}

/// One slide of the file.
#[derive(Default)]
struct Out {
    shapes: String,
    next: usize,
    charts: Vec<(String, ChartPart)>,
    images: Vec<(String, Vec<u8>)>,
    rel: usize,
}

impl Out {
    fn id(&mut self) -> usize {
        self.next += 1;
        self.next + 1
    }

    fn rel(&mut self) -> String {
        self.rel += 1;
        format!("rId{}", self.rel + 1)
    }

    /// A text box with no air inside; `ph` makes it the slide's title for PowerPoint's outline and for screen readers.
    fn text(&mut self, name: &str, ph: bool, rect: Rect, anchor: &str, paras: &[Para]) {
        let id = self.id();
        let (x, y, w, h) = emus(rect);
        let body: String = paras.iter().map(Para::xml).collect();
        let kind = if ph { "<p:nvPr><p:ph type=\"title\"/></p:nvPr>" } else { "<p:nvPr/>" };
        let locks = if ph { "<p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr>" } else { "<p:cNvSpPr txBox=\"1\"/>" };
        self.shapes.push_str(&format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{} {id}\"/>{locks}{kind}</p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"{anchor}\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{body}</p:txBody></p:sp>",
            esc(name)
        ));
    }

    fn picture(&mut self, name: &str, rect: Rect, png: Vec<u8>) {
        let id = self.id();
        let rel = self.rel();
        let (x, y, w, h) = emus(rect);
        self.shapes.push_str(&format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"Picture {id}\" descr=\"{}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{rel}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
            esc(name)
        ));
        self.images.push((rel, png));
    }

    fn line(&mut self, a: Pos2, b: Pos2, colour: u32) {
        let id = self.id();
        let (x, y, w, h) = emus(Rect::from_two_pos(a, b));
        self.shapes.push_str(&format!(
            "<p:cxnSp><p:nvCxnSpPr><p:cNvPr id=\"{id}\" name=\"Line {id}\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"line\"><a:avLst/></a:prstGeom><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></p:spPr></p:cxnSp>",
            hex6(colour)
        ));
    }
}

pub struct Options {
    pub title: String,
    /// Put in the speaker notes.
    pub notes: bool,
}

/// The deck as the bytes of a PowerPoint file.
pub fn build(ctx: &Ctx, o: &Options) -> Result<Vec<u8>> {
    crate::charts::tokens::with_deck_palette(ctx.deck.look.palette(), || package(ctx, o))
}

/// Writes the file through a temporary one, so a failure leaves no half-written file.
pub fn write(path: &std::path::Path, ctx: &Ctx, o: &Options) -> Result<()> {
    super::write_file(path, &build(ctx, o)?, "PowerPoint")
}

fn package(ctx: &Ctx, o: &Options) -> Result<Vec<u8>> {
    let list = ctx.out();
    if list.is_empty() {
        bail!("The deck has no slides to save. Add a slide first.");
    }
    let measure = crate::charts::pdf::PdfMeasure::new();
    let mut slides: Vec<(String, Out, String)> = Vec::new();
    for (n, (i, part)) in list.iter().enumerate() {
        let Some(s) = ctx.deck.slides.get(*i) else { continue };
        let (xml, out) = slide_xml(ctx, s, *part, n + 1, &measure).with_context(|| format!("Slide {} could not be written", n + 1))?;
        slides.push((xml, out, if o.notes { s.notes.trim().to_string() } else { String::new() }));
    }
    let any_notes = slides.iter().any(|s| !s.2.is_empty());
    let (w, h) = ctx.deck.size.points();
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    let mut put = |name: String, data: Vec<u8>| parts.push((name, data));
    let over = |part: &str, ty: &str| format!("<Override PartName=\"/{part}\" ContentType=\"application/vnd.openxmlformats-{ty}+xml\"/>");
    let mut ct = format!("{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"xlsx\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet\"/><Default Extension=\"png\" ContentType=\"image/png\"/>");
    ct += &over("ppt/presentation.xml", "officedocument.presentationml.presentation.main");
    ct += &over("ppt/slideMasters/slideMaster1.xml", "officedocument.presentationml.slideMaster");
    ct += &over("ppt/slideLayouts/slideLayout1.xml", "officedocument.presentationml.slideLayout");
    ct += &over("ppt/theme/theme1.xml", "officedocument.theme");
    ct += &over("docProps/core.xml", "package.core-properties");
    if any_notes {
        ct += &over("ppt/notesMasters/notesMaster1.xml", "officedocument.presentationml.notesMaster");
        ct += &over("ppt/theme/theme2.xml", "officedocument.theme");
    }
    let look = &ctx.deck.look;
    let p = look.palette();
    let theme = theme_xml_with([spec::INK, 0xFFFFFF, spec::INK_HEAD, spec::FILL_HEAD, p[0], p[1], p[2], p[3], p[4], p[5], p[0]].map(hex6), &ctx.deck.font);
    let group = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>";
    let ns = format!("xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"");
    let title_place = {
        let (x, y, cw, ch) = emus(Rect::from_min_size(pos2(spec::EDGE, spec::TITLE_TOP), vec2(w - spec::EDGE - spec::TITLE_RIGHT, 34.0)));
        format!("<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cw}\" cy=\"{ch}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\"/><a:lstStyle><a:lvl1pPr algn=\"l\"><a:buNone/><a:defRPr sz=\"2500\" b=\"1\"/></a:lvl1pPr></a:lstStyle><a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Title</a:t></a:r></a:p></p:txBody></p:sp>")
    };
    const MAP: &str = "<p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/>";
    let n = slides.len();
    put("ppt/slideMasters/slideMaster1.xml".into(), format!("{XML}<p:sldMaster {ns}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{group}{title_place}</p:spTree></p:cSld>{MAP}<p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst></p:sldMaster>").into_bytes());
    put("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), rels(&[("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"), ("rId2", "theme", "../theme/theme1.xml")]).into_bytes());
    put("ppt/slideLayouts/slideLayout1.xml".into(), format!("{XML}<p:sldLayout {ns} type=\"titleOnly\" preserve=\"1\"><p:cSld name=\"Title Only\"><p:spTree>{group}{title_place}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>").into_bytes());
    put("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(), rels(&[("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]).into_bytes());
    put("ppt/theme/theme1.xml".into(), format!("{XML}{theme}").into_bytes());
    let mut prels: Vec<(String, &str, String)> = vec![("rId1".into(), "slideMaster", "slideMasters/slideMaster1.xml".into())];
    prels.extend((0..n).map(|i| (format!("rId{}", i + 2), "slide", format!("slides/slide{}.xml", i + 1))));
    prels.push((format!("rId{}", n + 2), "theme", "theme/theme1.xml".into()));
    let mut notes_master = String::new();
    if any_notes {
        prels.push((format!("rId{}", n + 3), "notesMaster", "notesMasters/notesMaster1.xml".into()));
        notes_master = format!("<p:notesMasterIdLst><p:notesMasterId r:id=\"rId{}\"/></p:notesMasterIdLst>", n + 3);
        put("ppt/theme/theme2.xml".into(), format!("{XML}{theme}").into_bytes());
        put("ppt/notesMasters/notesMaster1.xml".into(), format!("{XML}<p:notesMaster {ns}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{group}{}</p:spTree></p:cSld>{MAP}</p:notesMaster>", notes_shapes(None)).into_bytes());
        put("ppt/notesMasters/_rels/notesMaster1.xml.rels".into(), rels(&[("rId1", "theme", "../theme/theme2.xml")]).into_bytes());
    }
    let ids: String = (0..n).map(|i| format!("<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 256 + i, i + 2)).collect();
    put("ppt/presentation.xml".into(), format!("{XML}<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst>{notes_master}<p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"{}\" cy=\"{}\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>", emu(w), emu(h)).into_bytes());
    let links = |r: &[(String, &str, String)]| rels(&r.iter().map(|(a, b, c)| (a.as_str(), *b, c.as_str())).collect::<Vec<_>>()).into_bytes();
    put("ppt/_rels/presentation.xml.rels".into(), links(&prels));
    // a picture used on many slides (the logo) is in the file once
    let mut media: Vec<Vec<u8>> = Vec::new();
    let mut chart_no = 0;
    for (i, (xml, out, notes)) in slides.into_iter().enumerate() {
        let k = i + 1;
        ct += &over(&format!("ppt/slides/slide{k}.xml"), "officedocument.presentationml.slide");
        let mut r: Vec<(String, &str, String)> = vec![("rId1".into(), "slideLayout", "../slideLayouts/slideLayout1.xml".into())];
        for (rel, c) in &out.charts {
            chart_no += 1;
            ct += &over(&format!("ppt/charts/chart{chart_no}.xml"), "officedocument.drawingml.chart");
            r.push((rel.clone(), "chart", format!("../charts/chart{chart_no}.xml")));
            put(format!("ppt/charts/chart{chart_no}.xml"), chart_xml(c).into_bytes());
            put(format!("ppt/charts/_rels/chart{chart_no}.xml.rels"), rels(&[("rId1", "package", &format!("../embeddings/Microsoft_Excel_Sheet{chart_no}.xlsx"))]).into_bytes());
            put(format!("ppt/embeddings/Microsoft_Excel_Sheet{chart_no}.xlsx"), workbook(c).with_context(|| format!("The numbers behind the chart on slide {k} could not be written"))?);
        }
        for (rel, png) in out.images {
            let at = media.iter().position(|m| *m == png).unwrap_or_else(|| {
                put(format!("ppt/media/image{}.png", media.len() + 1), png.clone());
                media.push(png);
                media.len() - 1
            });
            r.push((rel, "image", format!("../media/image{}.png", at + 1)));
        }
        if !notes.is_empty() {
            ct += &over(&format!("ppt/notesSlides/notesSlide{k}.xml"), "officedocument.presentationml.notesSlide");
            r.push((format!("rId{}", out.rel + 2), "notesSlide", format!("../notesSlides/notesSlide{k}.xml")));
            put(format!("ppt/notesSlides/notesSlide{k}.xml"), format!("{XML}<p:notes {ns}><p:cSld><p:spTree>{group}{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>", notes_shapes(Some(&notes))).into_bytes());
            put(format!("ppt/notesSlides/_rels/notesSlide{k}.xml.rels"), rels(&[("rId1", "notesMaster", "../notesMasters/notesMaster1.xml"), ("rId2", "slide", &format!("../slides/slide{k}.xml"))]).into_bytes());
        }
        put(format!("ppt/slides/slide{k}.xml"), xml.into_bytes());
        put(format!("ppt/slides/_rels/slide{k}.xml.rels"), links(&r));
    }
    ct += "</Types>";
    put("docProps/core.xml".into(), format!("{XML}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>", esc(&o.title), crate::edition::APP_NAME).into_bytes());
    put("_rels/.rels".into(), format!("{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>").into_bytes());
    let total: u64 = parts.iter().map(|(_, d)| d.len() as u64).sum();
    if total > MAX_PACKAGE_BYTES {
        bail!("The presentation would be over the 4 GB a PowerPoint file can hold. Take some pictures off the slides.");
    }
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // PowerPoint reads the list of parts first
    let head = ("[Content_Types].xml".to_string(), ct.into_bytes());
    for (name, data) in std::iter::once(&head).chain(&parts) {
        z.start_file(name.as_str(), opts).with_context(|| format!("The part {name} could not be added to the presentation"))?;
        z.write_all(data)?;
    }
    Ok(z.finish()?.into_inner())
}

/// The picture of the slide and the words of a notes page; the empty places of the notes master without words.
fn notes_shapes(words: Option<&str>) -> String {
    let text = words.map(|w| w.lines().map(|l| format!("<a:p><a:r><a:rPr lang=\"en-US\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>", esc(l))).collect::<String>()).unwrap_or_else(|| "<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Notes</a:t></a:r></a:p>".into());
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Slide Image\"/><p:cNvSpPr><a:spLocks noGrp=\"1\" noRot=\"1\" noChangeAspect=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"sldImg\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"685800\" y=\"1143000\"/><a:ext cx=\"5486400\" cy=\"3086100\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:sp><p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Notes\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"685800\" y=\"4400550\"/><a:ext cx=\"5486400\" cy=\"3600450\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/>{text}</p:txBody></p:sp>"
    )
}

fn slide_xml(ctx: &Ctx, s: &Slide, part: usize, number: usize, m: &dyn Measure) -> Result<(String, Out)> {
    let (w, h) = ctx.deck.size.points();
    let mut out = Out::default();
    let plain = s.layout.is_plain();
    let filled = plain && ctx.deck.cover == Cover::Colour;
    let main = ctx.deck.look.main();
    let title = ctx.title(s);
    if let Some(word) = ctx.deck.watermark.word() {
        watermark(&mut out, word, w, h, if filled { 0xFFFFFF } else { spec::INK });
    }
    if let (true, Some(l)) = (ctx.deck.show_logo, &ctx.deck.logo) {
        out.picture("Logo", scene::picture_rect(l, scene::logo_room(plain, w), !plain), l.png().context("The logo can't be read. Choose it again.")?);
    }
    if plain {
        let (bottom, top) = scene::cover_places(s.layout);
        let room = w * (1.0 - spec::COVER_RIGHT) - spec::COVER_EDGE;
        let ink = if filled { 0xFFFFFF } else { main };
        out.text("Title", true, Rect::from_min_max(pos2(spec::COVER_EDGE, 96.0), pos2(spec::COVER_EDGE + room, bottom)), "b", &[Para::one(&title, spec::COVER_PT, true, ink, spec::COVER_PT * spec::TITLE_LEADING)]);
        if !s.sub.trim().is_empty() {
            let paras: Vec<Para> = s.sub.lines().map(|l| Para::one(l, spec::COVER_SUB_PT, false, if filled { 0xFFFFFF } else { spec::INK_HEAD }, spec::COVER_SUB_PT * spec::COVER_SUB_LEADING)).collect();
            out.text("Words", false, Rect::from_min_max(pos2(spec::COVER_EDGE, top), pos2(spec::COVER_EDGE + room, h - 30.0)), "t", &paras);
        }
    } else {
        let room = w - spec::EDGE - spec::TITLE_RIGHT;
        out.text("Title", true, Rect::from_min_size(pos2(spec::EDGE, spec::TITLE_TOP), vec2(room, 34.0)), "t", &[Para::one(&title, spec::TITLE_PT, true, spec::INK, spec::TITLE_PT * spec::TITLE_LEADING)]);
        if !s.sub.trim().is_empty() {
            out.text("Subtitle", false, Rect::from_min_size(pos2(spec::EDGE, spec::SUB_TOP), vec2(room, 20.0)), "t", &[Para::one(s.sub.trim(), spec::SUB_PT, false, spec::INK_SUB, spec::SUB_PT * spec::LEADING)]);
        }
        for (r, it) in s.rects(ctx.deck.size).iter().zip(&s.items) {
            if let Some(it) = it {
                item(&mut out, ctx, s, it, r.rect, part, m)?;
            }
        }
        let y = h - 34.0;
        out.line(pos2(spec::EDGE, y), pos2(w - spec::EDGE, y), spec::LINE);
        let foot = |t: &str| Para::one(t, spec::NOTE_PT, false, spec::INK_FOOT, spec::NOTE_PT * spec::LEADING);
        let words = ctx.footer(s);
        if !words.is_empty() {
            out.text("Footer", false, Rect::from_min_size(pos2(spec::EDGE, y + 5.0), vec2(w - 2.0 * spec::EDGE - 40.0, 14.0)), "t", &[foot(&words)]);
        }
        if ctx.deck.number {
            let id = out.id();
            let (x, y, cw, ch) = emus(Rect::from_min_size(pos2(w - spec::EDGE - 40.0, y + 5.0), vec2(40.0, 14.0)));
            // a field: PowerPoint counts again when slides are moved
            out.shapes.push_str(&format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Slide number {id}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cw}\" cy=\"{ch}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\"/><a:lstStyle/><a:p><a:pPr algn=\"r\"/><a:fld id=\"{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}\" type=\"slidenum\"><a:rPr lang=\"en-US\" sz=\"950\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:rPr><a:t>{number}</a:t></a:fld></a:p></p:txBody></p:sp>", hex6(spec::INK_FOOT)));
        }
    }
    let bg = if filled { format!("<p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>", hex6(main)) } else { String::new() };
    let xml = format!("{XML}<p:sld xmlns:a=\"{NS_A}\" xmlns:r=\"{NS_R}\" xmlns:p=\"{NS_P}\"><p:cSld>{bg}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>", out.shapes);
    Ok((xml, out))
}

fn watermark(out: &mut Out, word: &str, w: f32, h: f32, colour: u32) {
    let id = out.id();
    let k = ((w - 40.0) / (content::wide(word, scene::WATERMARK_PT, true) * 1.15)).min(1.0);
    let pt = scene::WATERMARK_PT * k;
    let (x, y, cw, ch) = emus(Rect::from_center_size(pos2(w / 2.0, h / 2.0), vec2(w * 1.1, pt * 1.5)));
    let rot = ((360.0 + scene::WATERMARK_DEG) * 60_000.0) as i64;
    out.shapes.push_str(&format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Watermark\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm rot=\"{rot}\"><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cw}\" cy=\"{ch}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en-US\" sz=\"{}\" b=\"1\" spc=\"{}\"><a:solidFill><a:srgbClr val=\"{}\"><a:alpha val=\"6000\"/></a:srgbClr></a:solidFill></a:rPr><a:t>{word}</a:t></a:r></a:p></p:txBody></p:sp>", (pt * 100.0) as i64, (pt * 12.0) as i64, hex6(colour)));
}

fn item(out: &mut Out, ctx: &Ctx, s: &Slide, it: &SlideItem, rect: Rect, part: usize, m: &dyn Measure) -> Result<()> {
    let name = (ctx.name_of)(it);
    if let What::Words { size, .. } = &it.what {
        let pt = size.points();
        let paras: Vec<Para> = scene::live_text(it, ctx.numbers)
            .split('\n')
            .map(|l| {
                let (bullet, words) = scene::bullet_of(l);
                let runs = crate::report_marks::parse(words).into_iter().map(|r| (r.text, r.bold, spec::INK_ITEM)).collect();
                Para { runs, pt, align: "l", line_h: pt * spec::LEADING, after: scene::PARA_GAP, bullet: bullet.then(|| ctx.deck.look.main()) }
            })
            .collect();
        out.text("Text", false, rect, "t", &paras);
        return Ok(());
    }
    let mut body = rect;
    if it.head {
        out.text("Name", false, Rect::from_min_size(rect.min, vec2(rect.width(), 18.0)), "t", &[Para::one(&name, spec::HEAD_PT, true, spec::INK_ITEM, spec::HEAD_PT * spec::LEADING)]);
        body.min.y += spec::HEAD_H;
    }
    let Some(d) = ctx.numbers.get(&it.id) else {
        if ctx.deck.frozen.is_some() {
            return message(out, content::words::NEW_IN_FROZEN, body);
        }
        bail!("'{name}' is still being worked out. Wait a moment, then save again.");
    };
    match d {
        SlideData::Problem(m) => message(out, m, body),
        SlideData::Kpi(k) => {
            card(out, ctx, s, it, k, rect);
            Ok(())
        }
        SlideData::Image(i) => {
            let r = scene::picture_rect(i, body, false);
            out.picture(&name, r.translate(vec2((body.width() - r.width()) / 2.0, (body.height() - r.height()) / 2.0)), i.png()?);
            Ok(())
        }
        SlideData::Table(_) => {
            let Some(p) = content::plan_of(it, ctx.numbers, rect.size(), part) else { return Ok(()) };
            if p.pending {
                if ctx.deck.frozen.is_some() {
                    bail!("'{name}': {}", content::words::FREEZE_AGAIN);
                }
                bail!("The \"Other\" line of '{name}' is still being worked out. Wait a moment, then save again.");
            }
            table(out, &name, &p, body.min);
            Ok(())
        }
        SlideData::Chart { .. } | SlideData::Extended(_) => {
            let room = ChartRoom { axis_w: (body.width() - AXIS_W).max(60.0), plot_h: (body.height() - AXIS_H).max(40.0) as f64, pt: if body.width() < NARROW { CHART_PT_NARROW } else { CHART_PT }, values: true, deck: true };
            let made = match d {
                SlideData::Chart { data, scale } => {
                    if let Some(m) = data.empty_reason().map(|r| format!("No data to chart: {r}.")).or(data.non_finite()) {
                        return message(out, &m, body);
                    }
                    let show = data.spec.labels.mode != crate::charts::spec::LabelMode::None;
                    chart_body(data, scale, &ChartRoom { values: show, ..room })
                }
                SlideData::Extended(e) => match extended_body(e) {
                    Body::Chart(mut c) => {
                        c.fit.pt = room.pt;
                        Body::Chart(c)
                    }
                    b => b,
                },
                _ => return Ok(()),
            };
            match made {
                Body::Chart(mut c) => {
                    // the ticks say the unit already
                    if c.fit.numfmt.is_some() && c.bullet.is_none() {
                        c.unit = String::new();
                    }
                    let (id, rel) = (out.id(), out.rel());
                    out.shapes.push_str(&chart_frame(id, &rel, &format!("{name}: chart of {} categories", c.categories.len()), emus(body)));
                    out.charts.push((rel, c));
                    Ok(())
                }
                Body::Image { png, w, h, alt } => {
                    let k = (body.width() / w.max(1) as f32).min(body.height() / h.max(1) as f32);
                    out.picture(&alt, Rect::from_center_size(body.center(), vec2(w as f32 * k, h as f32 * k)), png);
                    Ok(())
                }
                // no chart of this form in PowerPoint: the app's own drawing as shapes
                _ => match scene::chart_layout(d, body, m) {
                    Ok(l) => shapes(out, &name, &l, body),
                    Err(m) => message(out, &m, body),
                },
            }
        }
    }
}

fn message(out: &mut Out, m: &str, rect: Rect) -> Result<()> {
    out.text("Message", false, rect, "t", &[Para::one(m, 13.0, false, spec::INK_SUB, 13.0 * spec::LEADING)]);
    Ok(())
}

fn card(out: &mut Out, ctx: &Ctx, s: &Slide, it: &SlideItem, k: &KpiText, rect: Rect) {
    let id = out.id();
    let ([a, mut b, c], gap, centred) = scene::kpi_sizes(rect.height());
    let room = rect.width() - 28.0;
    while b > 12.0 && content::wide(&k.value, b, true) > room {
        b -= 1.0;
    }
    let (name, line) = scene::kpi_lines(k, s, it, ctx);
    let cut = |t: &str, pt: f32, bold: bool, room: f32| crate::charts::axis::fit_text(t, room, &|x| content::wide(x, pt, bold));
    let align = if centred { "ctr" } else { "l" };
    let mut last = Para { align, ..Para::one(&cut(&line, c, false, room - 12.0), c, false, spec::INK_FOOT, c * spec::LEADING) };
    if let Some(d) = k.dot {
        last.runs.insert(0, ("\u{25cf} ".into(), false, scene::dot_colour(d)));
    }
    let paras = [
        Para { align, after: gap, ..Para::one(&cut(&name, a, true, room), a, true, spec::INK_SUB, a * spec::LEADING) },
        Para { align, after: gap, ..Para::one(&k.value, b, true, spec::INK, b * spec::TITLE_LEADING) },
        last,
    ];
    let (x, y, w, h) = emus(rect);
    let corner = (7.0 / rect.width().min(rect.height()) * 100_000.0) as i64;
    let body: String = paras.iter().map(Para::xml).collect();
    out.shapes.push_str(&format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"KPI card {id}\" descr=\"{}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"roundRect\"><a:avLst><a:gd name=\"adj\" fmla=\"val {corner}\"/></a:avLst></a:prstGeom><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"177800\" tIns=\"0\" rIns=\"127000\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/>{body}</p:txBody></p:sp>",
        esc(&format!("{name}: {} {line}", k.value)),
        hex6(spec::FILL_CARD),
        hex6(spec::LINE)
    ));
}

fn table(out: &mut Out, name: &str, p: &TablePlan, at: Pos2) {
    let id = out.id();
    let size = (p.pt * 100.0) as i64;
    let pad = emu(spec::CELL_PAD);
    let none = |t: &str| format!("<a:{t} w=\"0\"><a:noFill/></a:{t}>");
    let sides = format!("{}{}{}", none("lnL"), none("lnR"), none("lnT"));
    let cell = |text: &str, left: bool, indent: f32, bold: bool, ink: u32, fill: Option<u32>, under: Option<u32>, anchor: &str| {
        // an empty cell has no run: PowerPoint would give it the usual 18 points, and a taller row
        let run = if text.is_empty() { String::new() } else { format!("<a:r><a:rPr lang=\"en-US\" sz=\"{size}\" b=\"{}\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:rPr><a:t>{}</a:t></a:r>", u8::from(bold), hex6(ink), esc(text)) };
        let bottom = under.map_or_else(|| none("lnB"), |c| format!("<a:lnB w=\"9525\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:lnB>", hex6(c)));
        let fill = fill.map_or_else(|| "<a:noFill/>".to_string(), |c| format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex6(c)));
        format!("<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{}\"/>{run}<a:endParaRPr lang=\"en-US\" sz=\"{size}\"/></a:p></a:txBody><a:tcPr marL=\"{}\" marR=\"{pad}\" marT=\"0\" marB=\"0\" anchor=\"{anchor}\">{sides}{bottom}{fill}</a:tcPr></a:tc>", if left { "l" } else { "r" }, pad + emu(indent))
    };
    let grid: String = p.widths.iter().map(|w| format!("<a:gridCol w=\"{}\"/>", emu(*w))).collect();
    let mut rows = format!("<a:tr h=\"{}\">{}</a:tr>", emu(p.head_h), p.head.iter().enumerate().map(|(i, h)| cell(&h.join(" "), i < p.labels, 0.0, true, spec::INK_HEAD, Some(spec::FILL_HEAD), Some(spec::LINE_HEAD), "ctr")).collect::<String>());
    for (l, total) in p.lines.iter().map(|l| (l, false)).chain(p.total.iter().map(|l| (l, true))) {
        let cells: String = l.cells.iter().enumerate().map(|(i, c)| cell(c, i < p.labels, if i == 0 { l.level as f32 * content::LEVEL_W } else { 0.0 }, l.bold || total, spec::INK, total.then_some(spec::FILL_CARD), (!total).then_some(spec::LINE), "ctr")).collect();
        rows.push_str(&format!("<a:tr h=\"{}\">{cells}</a:tr>", emu(spec::TABLE_ROW_H)));
    }
    let n = p.lines.len() + usize::from(p.total.is_some());
    let high = p.head_h + n as f32 * spec::TABLE_ROW_H;
    let (x, y, w, h) = emus(Rect::from_min_size(at, vec2(p.widths.iter().sum(), high)));
    out.shapes.push_str(&format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Table {id}\" descr=\"{}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\"/><a:tblGrid>{grid}</a:tblGrid>{rows}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
        esc(name)
    ));
    if !p.note.is_empty() {
        out.text("Table note", false, Rect::from_min_size(pos2(at.x, at.y + high + 4.0), vec2(p.widths.iter().sum(), 14.0)), "t", &[Para::one(&p.note, spec::NOTE_PT, false, spec::INK_FOOT, spec::NOTE_PT * spec::LEADING)]);
    }
}

// ------------------------------------------------------------------------------------------------ a drawing as shapes

/// The outline of a mark as straight pieces.
fn outline(p: &Prim) -> Vec<Vec<Pos2>> {
    let ring = |c: Pos2, r: f32| -> Vec<Pos2> {
        let n = if r < 6.0 { 16 } else { 48 };
        (0..n).map(|i| i as f32 / n as f32 * std::f32::consts::TAU).map(|a| pos2(c.x + r * a.cos(), c.y + r * a.sin())).collect()
    };
    match p {
        Prim::Rect { rect, round, .. } => {
            let half = rect.width().min(rect.height()) / 2.0;
            let r = round.map(|r| r.min(half).max(0.0));
            let corner = |c: Pos2, r: f32, from: f32| (0..=4).map(move |k| from + k as f32 / 4.0 * std::f32::consts::FRAC_PI_2).map(move |a| pos2(c.x + r * a.cos(), c.y + r * a.sin()));
            use std::f32::consts::PI;
            let pts: Vec<Pos2> = corner(rect.min + vec2(r[0], r[0]), r[0], PI)
                .chain(corner(rect.right_top() + vec2(-r[1], r[1]), r[1], 1.5 * PI))
                .chain(corner(rect.max - vec2(r[3], r[3]), r[3], 0.0))
                .chain(corner(rect.left_bottom() + vec2(r[2], -r[2]), r[2], 0.5 * PI))
                .collect();
            let mut out: Vec<Pos2> = Vec::new();
            for q in pts {
                if out.last().is_none_or(|l| l.distance(q) > 0.01) {
                    out.push(q);
                }
            }
            vec![out]
        }
        Prim::Line { a, b, .. } => vec![vec![*a, *b]],
        // PowerPoint leaves out what two outlines share, so only a single one is given as it is
        Prim::Flat { outline, .. } if outline.len() == 1 => outline.clone(),
        Prim::Tris { tris, .. } | Prim::Flat { tris, .. } => tris.iter().map(|t| t.to_vec()).collect(),
        Prim::Circle { c, r, .. } | Prim::Outline { c, r, .. } => vec![ring(*c, *r)],
        Prim::Image { .. } => Vec::new(),
    }
}

/// How a mark is painted: its colour, and the width of its line when it is one (closed or open).
fn paint(p: &Prim) -> (Color32, Option<(f32, bool)>) {
    match p {
        Prim::Rect { fill, .. } | Prim::Tris { fill, .. } | Prim::Flat { fill, .. } | Prim::Circle { fill, .. } => (*fill, None),
        Prim::Line { w, col, .. } => (*col, Some((*w, false))),
        Prim::Outline { w, col, .. } => (*col, Some((*w, true))),
        Prim::Image { .. } => (Color32::TRANSPARENT, None),
    }
}

/// The app's own drawing of a chart as one group of shapes: marks of one colour are one shape, so a chart of thousands of points
/// stays light.
fn shapes(out: &mut Out, name: &str, l: &ChartLayout, room: Rect) -> Result<()> {
    let group = out.id();
    let (gx, gy, gw, gh) = emus(room);
    let mut inner = Out { next: out.next, rel: out.rel, ..Out::default() };
    // a ring around a disc is a larger disc under it
    let mut marks: Vec<Prim> = Vec::new();
    for p in &l.prims {
        if let Prim::Circle { c, r, ring: Some((w, col)), .. } = p {
            marks.push(Prim::Circle { c: *c, r: r + w, fill: *col, ring: None });
        }
        marks.push(p.clone());
    }
    let mut i = 0;
    while i < marks.len() {
        if let Prim::Image { rect, pic } = &marks[i] {
            inner.picture(name, *rect, pic.png()?);
            i += 1;
            continue;
        }
        let how = paint(&marks[i]);
        let mut j = i;
        while j < marks.len() && !matches!(marks[j], Prim::Image { .. }) && paint(&marks[j]) == how {
            j += 1;
        }
        let paths: Vec<Vec<Pos2>> = marks[i..j].iter().flat_map(outline).filter(|p| p.len() > 1).collect();
        i = j;
        let box_ = paths.iter().flatten().fold(Rect::NOTHING, |r, p| r.union(Rect::from_min_max(*p, *p)));
        if how.0.a() == 0 || paths.is_empty() {
            continue;
        }
        let id = inner.id();
        let (x, y, w, h) = emus(box_);
        let (w, h) = (w.max(1), h.max(1));
        let open = matches!(how.1, Some((_, false)));
        let at = |p: &Pos2| format!("<a:pt x=\"{}\" y=\"{}\"/>", emu(p.x) - x, emu(p.y) - y);
        let geom: String = paths
            .iter()
            .map(|p| {
                let rest: String = p[1..].iter().map(|q| format!("<a:lnTo>{}</a:lnTo>", at(q))).collect();
                format!("<a:path w=\"{w}\" h=\"{h}\"{}><a:moveTo>{}</a:moveTo>{rest}{}</a:path>", if open { " fill=\"none\"" } else { "" }, at(&p[0]), if open { "" } else { "<a:close/>" })
            })
            .collect();
        let [r, g, b, a] = how.0.to_srgba_unmultiplied();
        let colour = format!("<a:solidFill><a:srgbClr val=\"{r:02X}{g:02X}{b:02X}\">{}</a:srgbClr></a:solidFill>", if a < 255 { format!("<a:alpha val=\"{}\"/>", a as u32 * 100_000 / 255) } else { String::new() });
        let style = match how.1 {
            Some((lw, _)) => format!("<a:noFill/><a:ln w=\"{}\" cap=\"rnd\">{colour}<a:round/></a:ln>", emu(lw)),
            None => format!("{colour}<a:ln><a:noFill/></a:ln>"),
        };
        inner.shapes.push_str(&format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Marks {id}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:custGeom><a:avLst/><a:gdLst/><a:ahLst/><a:cxnLst/><a:rect l=\"0\" t=\"0\" r=\"r\" b=\"b\"/><a:pathLst>{geom}</a:pathLst></a:custGeom>{style}</p:spPr></p:sp>"));
    }
    for t in l.texts.iter().filter(|t| !t.text.trim().is_empty()) {
        let id = inner.id();
        // the box is as wide as the words and centred on them; its text may run a little past it
        let (tw, th) = if t.angle == 0.0 { (t.rect.width(), t.rect.height()) } else { (content::wide(&t.text, t.pt, false), t.pt * spec::LEADING) };
        let (x, y, w, h) = emus(Rect::from_center_size(t.rect.center(), vec2(tw, th)));
        let rot = if t.angle == 0.0 { String::new() } else { format!(" rot=\"{}\"", ((t.angle.to_degrees() + 360.0) % 360.0 * 60_000.0) as i64) };
        let paras: String = t.text.lines().map(|line| Para { align: "ctr", ..Para::one(line, t.pt, t.face != Face::Regular, rgb_of(t.colour), t.pt * 1.2) }.xml()).collect();
        inner.shapes.push_str(&format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Label {id}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm{rot}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"none\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/>{paras}</p:txBody></p:sp>"));
    }
    out.shapes.push_str(&format!("<p:grpSp><p:nvGrpSpPr><p:cNvPr id=\"{group}\" name=\"Chart {group}\" descr=\"{}\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"{gx}\" y=\"{gy}\"/><a:ext cx=\"{gw}\" cy=\"{gh}\"/><a:chOff x=\"{gx}\" y=\"{gy}\"/><a:chExt cx=\"{gw}\" cy=\"{gh}\"/></a:xfrm></p:grpSpPr>{}</p:grpSp>", esc(name), inner.shapes));
    (out.next, out.rel) = (inner.next, inner.rel);
    out.images.extend(inner.images);
    Ok(())
}

/// A drawing without pictures as shapes for another deck's slide; their ids start at `first`.
pub(crate) fn drawing_xml(name: &str, l: &ChartLayout, room: Rect, first: usize) -> Result<String> {
    let mut out = Out { next: first - 1, ..Out::default() };
    shapes(&mut out, name, l, room)?;
    Ok(out.shapes)
}

fn rgb_of(c: Color32) -> u32 {
    (u32::from(c.r()) << 16) | (u32::from(c.g()) << 8) | u32::from(c.b())
}
